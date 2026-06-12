//! Scandals: contract violations the multisig permits, each reproduced as a
//! narrative `Report`.
//!
//! A "scandal" here is a broken invariant among actors: behavior the program
//! should forbid (or two code paths that should agree but don't), demonstrated
//! by driving the real instructions through the anchor-litesvm test layer and
//! letting the resulting Markdown report tell the story. These are not tests of
//! intended behavior; every one of them is a defect we want on the record.
//!
//! Presentation: each report states the evidence as a "before -> after, and
//! what it means" table rather than a checklist of passing assertions. A green
//! checklist reads as "all good," which is exactly backwards here (every line is
//! a confirmed violation), so the neutral table plus a plain-English meaning
//! column carries the reading instead. The assertions still have teeth: they are
//! plain `assert_eq!`s, so a defect that stops reproducing fails the test.
//!
//! The reports land in `target/md-reports/` by default (or this repo's
//! `scandals/` folder via `just scandals`), alongside the happy-path suites.

use litesvm_utils::{
    md_table, Aliases, Keypair, LiteSvmBackend, MarkdownBlock, Report, Signer, TestSVM,
    TransactionHelpers,
};
use pinocchio_multisig::state::ProposalType;
use solana_instruction::{AccountMeta, Instruction};

mod common;
use common::*;

/// A scandal report with a standing caveat at the top: it PASSES when the defect
/// reproduces, so neither the green status nor the rows below describe correct
/// behavior. Without this, a reader landing on one report file (away from the
/// folder README) could read "PASS" as "all clear."
fn scandal_report(title: &str, intent: &str) -> Report {
    let mut md = Report::new(title, intent);
    md.note(
        "How to read this: a scandal report PASSES when the defect reproduces, \
         so the green status and every row below confirm a contract violation, \
         not correct behavior.",
    );
    md
}

/// Execute a send through the inner `LiteSVM`'s `TransactionHelpers` path,
/// which returns the richer `TransactionResult` the Mermaid renderers hang on,
/// and embed its diagrams into the report. The trait-level `TestSVM::send` we
/// use elsewhere returns a lighter model that carries only the text CPI tree.
///
/// Two renderers earn their place for a Pinocchio program: the authority
/// flowchart (`authority_graph_string`, who signed and what the program wrote)
/// and the CPI sequence (`mermaid_string_with_lifelines`). The authority
/// *sequenceDiagram* (`authority_mermaid_string`) comes back empty on this path,
/// so we do not embed it.
fn send_ok_with_diagrams(
    md: &mut Report,
    svm: &mut LiteSvmBackend,
    ix: Instruction,
    signers: &[&Keypair],
    aliases: &Aliases,
    include_cpi_tree: bool,
) {
    let result = svm.svm_mut().send_ok(ix, signers, aliases);
    embed_mermaid(
        md,
        "Authority flow (signers in green, the program in blue, accounts it wrote in yellow)",
        &result.authority_graph_string(),
    );
    if include_cpi_tree {
        embed_mermaid(md, "CPI tree (the buffered instruction replayed)", &result.mermaid_string_with_lifelines());
    }
}

/// The diagram strings arrive already fenced (```mermaid ... ```); peel the
/// fence so `MarkdownBlock::Fenced` can re-wrap cleanly, and skip empties.
fn embed_mermaid(md: &mut Report, label: &str, fenced: &str) {
    let inner = fenced.strip_prefix("```mermaid\n").unwrap_or(fenced);
    let body = inner
        .strip_suffix("```\n")
        .or_else(|| inner.strip_suffix("```"))
        .unwrap_or(inner)
        .to_string();
    if !body.trim().is_empty() {
        md.block(label, MarkdownBlock::Fenced { lang: "mermaid".into(), body });
    }
}

/// Scandal 1: a single vote makes the proposal permanently unexecutable.
///
/// `Vote` reads and writes `ProposalState` through its packed wire format
/// (`from_bytes`/`to_bytes`); `ExecuteTransaction` (and `CreateProposal`) read
/// it through a raw `repr(C)` pointer cast. The two layouts disagree about
/// where every field past `proposal_id` lives, because `u64` alignment in the
/// repr(C) form inserts padding the packed form omits. The moment anyone votes,
/// Vote rewrites the whole header packed, and packed `to_bytes` fills only
/// bytes 0..25. That zeroes the bytes execute relies on. The first casualty is
/// the PDA bump: execute reads it at repr(C) byte 26, which Vote has just
/// zeroed, so execution fails PDA validation before it ever reaches the vote
/// tally. The tally is the second casualty (packed byte 21 versus repr(C) byte
/// 27), but execution never gets that far.
#[test]
fn scandal_a_vote_bricks_execution() {
    let mut md = scandal_report(
        "Scandal: a single vote makes the proposal unexecutable",
        "Vote writes the proposal in a packed layout; CreateProposal and \
         ExecuteTransaction read it as repr(C). The two layouts place every \
         field past proposal_id at different offsets, so one vote zeroes the \
         bump Execute validates (repr(C) byte 26) and the proposal can never \
         execute again.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);
    let admin_1 = svm.actor("Admin:1", FUND);
    let admin_2 = svm.actor("Admin:2", FUND);

    md.step("Setup: a two-admin multisig that requires a single yes vote (threshold 1)");
    init_multisig(&mut svm, &world, 1, &[admin_1.pubkey(), admin_2.pubkey()], &[]);
    let (proposal, proposal_bump) =
        create_proposal(&mut svm, &world, &admin_1, 0, ProposalType::Cpi as u8);

    // The proposal as CreateProposal left it (repr(C)): the real bump sits at
    // byte 26, and the vote counters are still zero everywhere.
    let before = svm.get_account(&proposal).expect("proposal exists").data;
    assert_eq!(before[26], proposal_bump, "create stores the real bump at repr(C) byte 26");
    assert_eq!(before[21], 0, "no vote recorded yet at packed byte 21");
    assert_eq!(before[27], 0, "no vote recorded yet at repr(C) byte 27");
    let voters_before = proposal_voters(&svm, &proposal).len();

    md.step("Action: Admin:1 votes yes, then we read the same account back two ways");
    vote(&mut svm, &world, &admin_1, proposal, proposal_bump, 1);

    let after = svm.get_account(&proposal).expect("proposal exists").data;
    let voters_after = proposal_voters(&svm, &proposal);
    // Enforce the scandal: the vote landed at byte 21, byte 27 (what Execute
    // reads) is untouched, and byte 26 (the bump Execute validates) is zeroed.
    assert_eq!(after[21], 1, "Vote records the yes at packed byte 21");
    assert_eq!(after[27], 0, "Execute's repr(C) yes_votes byte stays zero");
    assert_eq!(after[26], 0, "Vote's packed write zeroed the bump byte Execute reads");
    assert_eq!(voters_after.len(), 1);
    assert_eq!(voters_after[0], admin_1.pubkey().to_bytes());

    md.block(
        "Before and after Admin:1's single yes vote",
        md_table!(
            "Observation", "Before the vote", "After the vote", "What it means";
            "voter roster", format!("{voters_before} voters"), "Admin:1", "the vote was accepted and recorded";
            "yes_votes at packed byte 21 (where Vote writes)", before[21], after[21], "the tally Vote maintains sees the vote";
            "yes_votes at repr(C) byte 27 (where Execute reads)", before[27], after[27], "Execute reads a byte Vote never writes, so the vote is invisible to the quorum gate";
            "PDA bump at repr(C) byte 26 (what Execute validates)", before[26], after[26], "Vote's packed write zeroed it, so Execute's PDA check now fails";
        ),
    );

    md.step("Consequence: execution fails PDA validation on the zeroed bump");
    let buffer = system_transfer_buffer(1);
    let transaction = create_transaction(&mut svm, &world.payer, 0, 10, &buffer);
    let ix = execute_transaction_ix(&world, proposal, transaction, &[]);
    let rejection = send_err(&mut svm, ix, &[&world.payer]);
    md.block(
        "execution rejected (bump read as 0, so the derived PDA no longer matches)",
        MarkdownBlock::Fenced { lang: "console".into(), body: rejection },
    );
    md.note(
        "A freshly created proposal is executable; the first vote bricks it for \
         good, because the tally and the bump both move out from under Execute.",
    );
}

/// Scandal 2: an M-of-N multisig that executes with zero approvals.
///
/// `init_multisig` validates only `num_members >= num_admins`; it never checks
/// that `min_threshold > 0` (or that it is reachable). `ExecuteTransaction`'s
/// only quorum gate is `yes_votes < min_threshold`. Set the threshold to zero
/// (which init happily accepts) and the gate becomes `0 < 0`, which is false,
/// so any proposal executes with no votes at all. This is the configuration the
/// entire execute suite is forced to use, precisely because Scandal 1 makes
/// real votes unusable.
#[test]
fn scandal_execution_without_consensus() {
    let mut md = scandal_report(
        "Scandal: a treasury transfer executes with zero approvals",
        "init_multisig accepts min_threshold = 0 with no lower bound, and the \
         execution gate is `yes_votes < min_threshold`. With threshold 0 the \
         gate is `0 < 0` (false), so a proposal moves real funds without a \
         single recorded vote.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);
    let admin_1 = svm.actor("Admin:1", FUND);
    let admin_2 = svm.actor("Admin:2", FUND);

    md.step("Setup: a two-admin multisig configured to require zero votes (threshold 0)");
    md.note(
        "An M-of-N multisig that needs 0 approvals is a contradiction in terms, \
         yet init_multisig validates only `num_members >= num_admins` and lets \
         this through.",
    );
    init_multisig(&mut svm, &world, 0, &[admin_1.pubkey(), admin_2.pubkey()], &[]);

    let source = svm.actor("Source", 1_000_000_000);
    let destination = svm.actor("Destination", 100_000_000);

    md.step("Action: Admin:1 opens a CPI proposal to move 0.05 SOL, and nobody votes");
    let (proposal, _) = create_proposal(&mut svm, &world, &admin_1, 1, ProposalType::Cpi as u8);
    let buffer = system_transfer_buffer(50_000_000);
    let transaction = create_transaction(&mut svm, &world.payer, 0, 10, &buffer);

    let yes_before = proposal_state(&svm, &proposal).yes_votes;
    let roster_before = proposal_voters(&svm, &proposal).len();
    let source_before = svm.get_account(&source.pubkey()).unwrap().lamports;
    let dest_before = svm.get_account(&destination.pubkey()).unwrap().lamports;
    let index_before = multisig_state(&svm, &world).transaction_index;

    md.step("Execute with no approvals on record");
    let ix = execute_transaction_ix(
        &world,
        proposal,
        transaction,
        &[
            AccountMeta::new(source.pubkey(), true),
            AccountMeta::new(destination.pubkey(), false),
        ],
    );
    let aliases = Aliases::with_well_known()
        .with(program_id(), "pinocchio_multisig")
        .with(world.multisig, "Multisig")
        .with(world.treasury, "Treasury")
        .with(proposal, "Proposal:1")
        .with(transaction, "Transaction:10")
        .with(source.pubkey(), "Source")
        .with(destination.pubkey(), "Destination")
        .with(world.payer.pubkey(), "Payer");
    md.note(
        "The diagrams below come from the executed transaction itself: the \
         authority flowchart shows every signer and every account the program \
         wrote, and nowhere in it is an approval gate. Source and Payer sign, \
         the program writes the treasury-side accounts, and the funds land in \
         Destination.",
    );
    send_ok_with_diagrams(&mut md, &mut svm, ix, &[&world.payer, &source], &aliases, true);

    let yes_after = proposal_state(&svm, &proposal).yes_votes;
    let roster_after = proposal_voters(&svm, &proposal).len();
    let source_after = svm.get_account(&source.pubkey()).unwrap().lamports;
    let dest_after = svm.get_account(&destination.pubkey()).unwrap().lamports;
    let index_after = multisig_state(&svm, &world).transaction_index;
    assert_eq!(source_before - source_after, 50_000_000, "source debited exactly 0.05 SOL");
    assert_eq!(dest_after - dest_before, 50_000_000, "destination credited exactly 0.05 SOL");
    assert_eq!(index_after, index_before + 1, "the transfer counts as one executed transaction");

    md.step("After: the money moved, and not one vote was ever cast");
    md.block(
        "Before and after execution",
        md_table!(
            "Observation", "Before execute", "After execute", "What it means";
            "recorded yes votes", yes_before, yes_after, "the transfer cleared with zero approvals";
            "voter roster size", roster_before, roster_after, "nobody voted, before or after";
            "Source balance (lamports)", source_before, source_after, "debited 0.05 SOL (50000000 lamports)";
            "Destination balance (lamports)", dest_before, dest_after, "credited 0.05 SOL (50000000 lamports)";
            "multisig transaction_index", index_before, index_after, "the program records the transfer as executed";
        ),
    );
}

/// Scandal 3: a non-member finalizes a governance change.
///
/// `ExecuteTransaction` checks only `payer.is_signer()`; it never confirms the
/// executor is a member, let alone an admin. The `UpdateMultisig` path it
/// dispatches to repeats the same omission. So an outsider who has never been
/// added to the multisig can be the one to pull the trigger on a config change,
/// as long as some admin opened the proposal first (and threshold 0 lets it
/// through, per Scandal 2).
#[test]
fn scandal_any_signer_can_execute() {
    let mut md = scandal_report(
        "Scandal: an outsider finalizes a config change",
        "ExecuteTransaction authorizes the executor with `payer.is_signer()` \
         and nothing more. An account that is not a member or admin can \
         finalize a proposal, here raising the multisig's spending limit.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);
    let admin_1 = svm.actor("Admin:1", FUND);
    let admin_2 = svm.actor("Admin:2", FUND);
    let outsider = svm.actor("Outsider", FUND);

    md.step("Setup: a two-admin multisig (threshold 0); Outsider is not in the member set");
    init_multisig(&mut svm, &world, 0, &[admin_1.pubkey(), admin_2.pubkey()], &[]);

    md.step("Admin:1 opens an UpdateMultisig proposal to set the spending limit to 1 SOL");
    let (proposal, _) =
        create_proposal(&mut svm, &world, &admin_1, 1, ProposalType::UpdateMultisig as u8);
    let buffer = update_multisig_buffer(2, 1_000_000_000, 0);
    let transaction = create_transaction(&mut svm, &world.payer, 0, 10, &buffer);

    let limit_before = multisig_state(&svm, &world).spending_limit;
    let index_before = multisig_state(&svm, &world).transaction_index;

    md.step("Action: Outsider (a non-member) executes the proposal, signing only for themselves");
    let ix = execute_transaction_ix_as(&outsider.pubkey(), &world, proposal, transaction, &[]);
    let aliases = Aliases::with_well_known()
        .with(program_id(), "pinocchio_multisig")
        .with(world.multisig, "Multisig")
        .with(proposal, "Proposal:1")
        .with(transaction, "Transaction:10")
        .with(outsider.pubkey(), "Outsider")
        .with(admin_1.pubkey(), "Admin:1")
        .with(admin_2.pubkey(), "Admin:2");
    md.note(
        "In the authority flowchart below, the single signer arrow into the \
         program comes from Outsider, who appears nowhere in the member roster. \
         That one signature is the whole of the authorization.",
    );
    send_ok_with_diagrams(&mut md, &mut svm, ix, &[&outsider], &aliases, false);

    let limit_after = multisig_state(&svm, &world).spending_limit;
    let index_after = multisig_state(&svm, &world).transaction_index;
    assert_eq!(limit_after, 1_000_000_000, "the spending limit was raised to 1 SOL");
    assert_eq!(index_after, index_before + 1, "the change counts as one executed transaction");

    md.step("After: the config changed at the hand of someone with no membership");
    md.block(
        "Before and after Outsider executed the proposal",
        md_table!(
            "Observation", "Before execute", "After execute", "What it means";
            "spending_limit (lamports)", limit_before, limit_after, "raised to 1 SOL by a non-member; Execute checks only payer.is_signer()";
            "multisig transaction_index", index_before, index_after, "the config change is recorded as executed";
            "was the executor ever a member?", "Outsider: no", "Outsider: still no", "no membership was required to finalize the change";
        ),
    );
}

/// Scandal 4: changing a vote underflows the opposing counter.
///
/// When a member who has already voted votes again, `Vote` adjusts the counters
/// with unchecked `+= 1` / `-= 1` on `u8`. Voting no, then no again, runs
/// `yes_votes -= 1` while `yes_votes` is still 0. Solana's SBF release build
/// has overflow checks off, so this wraps to 255 instead of trapping: one
/// member, voting no twice, fabricates 255 phantom yes votes in the ledger.
#[test]
fn scandal_revote_underflows_the_counter() {
    let mut md = scandal_report(
        "Scandal: voting no twice fabricates 255 yes votes",
        "Vote adjusts its u8 counters with unchecked arithmetic. A member who \
         votes no, then no again, triggers `yes_votes -= 1` at zero; with SBF \
         overflow checks off this wraps to 255, corrupting the tally.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);
    let admin_1 = svm.actor("Admin:1", FUND);
    let admin_2 = svm.actor("Admin:2", FUND);

    md.step("Setup: a two-admin multisig with one live proposal");
    init_multisig(&mut svm, &world, 2, &[admin_1.pubkey(), admin_2.pubkey()], &[]);
    let (proposal, proposal_bump) =
        create_proposal(&mut svm, &world, &admin_1, 0, ProposalType::Cpi as u8);

    md.step("Action: Admin:1 votes no");
    vote(&mut svm, &world, &admin_1, proposal, proposal_bump, 0);
    let yes_1 = proposal_state(&svm, &proposal).yes_votes;
    let no_1 = proposal_state(&svm, &proposal).no_votes;
    let roster_1 = proposal_voters(&svm, &proposal).len();
    assert_eq!(yes_1, 0, "one no vote leaves yes_votes at zero");
    assert_eq!(no_1, 1, "one no vote sets no_votes to one");

    md.step("Action: Admin:1 votes no again (a redundant re-vote, not a change of mind)");
    vote(&mut svm, &world, &admin_1, proposal, proposal_bump, 0);
    let yes_2 = proposal_state(&svm, &proposal).yes_votes;
    let no_2 = proposal_state(&svm, &proposal).no_votes;
    let roster_2 = proposal_voters(&svm, &proposal).len();
    assert_eq!(yes_2, 255, "yes_votes -= 1 underflowed from 0 to 255");
    assert_eq!(no_2, 2, "no_votes was incremented a second time");
    assert_eq!(roster_2, 1, "the roster still holds a single voter");

    md.step("After: the redundant vote corrupted the tally");
    md.block(
        "Before and after Admin:1's redundant second 'no' vote",
        md_table!(
            "Observation", "Before (after 1st no)", "After (after 2nd no)", "What it means";
            "yes_votes", yes_1, yes_2, "`yes_votes -= 1` ran at 0 and wrapped to 255 (SBF overflow checks off)";
            "no_votes", no_1, no_2, "the redundant vote was counted a second time";
            "voter roster size", roster_1, roster_2, "still one voter; the 255 is fabricated, not real";
        ),
    );
    md.note(
        "Paired with a threshold this corrupted value trivially clears, this is \
         a one-account path to a passing proposal (modulo Scandal 1, which keeps \
         execution reading a different byte).",
    );
}
