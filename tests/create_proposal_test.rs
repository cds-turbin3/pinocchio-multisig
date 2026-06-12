//! CreateProposal: the happy path plus the rejection catalog (uninitialized
//! multisig, duplicate proposal, foreign "multisig" account, malformed data,
//! wrong PDA, non-admin creator).

use litesvm_utils::{MarkdownBlock, Report, Signer, TestSVM};
use pinocchio_multisig::state::ProposalType;

mod common;
use common::*;

#[test]
fn test_create_proposal() {
    let mut md = Report::new(
        "CreateProposal: an admin opens a proposal",
        "The proposal PDA is seeded by the multisig and a caller-chosen primary \
         seed. Creation records the id, status Draft, and the tx type.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);

    md.step("Setup: initialize the multisig (payer is implicitly allowed: no members)");
    init_multisig(&mut svm, &world, 2, &[], &[]);

    md.step("Action: payer creates proposal with primary seed 1, type Cpi");
    let (proposal, _bump) =
        create_proposal(&mut svm, &world, &world.payer, 1, ProposalType::Cpi as u8);

    md.step("After: the proposal header round-trips the args");
    let state = proposal_state(&svm, &proposal);
    md.check("proposal_id", 1u16, state.proposal_id);
    md.check("status is Draft", 0u8, state.status as u8);
    md.check("tx_type is Cpi", 0u8, state.tx_type as u8);
}

#[test]
fn test_create_proposal_multisig_not_initialized() {
    let mut md = Report::new(
        "CreateProposal: uninitialized multisig is rejected",
        "The multisig PDA is derived but never initialized, so there is no \
         account behind it; a proposal against thin air must fail.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);

    md.step("Action: create a proposal without ever calling init_multisig → must fail");
    let (proposal, _) = proposal_pda(&world.multisig, 0);
    let ix = create_proposal_ix(
        &world.payer,
        proposal,
        world.multisig,
        0,
        0,
        ProposalType::Cpi as u8,
    );
    let rejection = send_err(&mut svm, ix, &[&world.payer]);
    md.block(
        "rejection",
        MarkdownBlock::Fenced { lang: "console".into(), body: rejection },
    );

    md.step("After: no proposal account was created");
    md.check("proposal account exists", false, svm.get_account(&proposal).is_some());
}

#[test]
fn test_create_proposal_account_already_exists() {
    let mut md = Report::new(
        "CreateProposal: duplicate proposal is rejected",
        "A proposal PDA is created exactly once; the identical create replayed \
         against the now-existing account must fail.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);

    md.step("Setup: initialize the multisig and create Proposal:1");
    init_multisig(&mut svm, &world, 2, &[], &[]);
    let (proposal, _) = create_proposal(&mut svm, &world, &world.payer, 1, ProposalType::Cpi as u8);

    md.step("Action: the identical create against the existing account → must fail");
    let ix = create_proposal_ix(
        &world.payer,
        proposal,
        world.multisig,
        FAR_EXPIRY,
        1,
        ProposalType::Cpi as u8,
    );
    let rejection = send_err(&mut svm, ix, &[&world.payer]);
    md.block(
        "rejection",
        MarkdownBlock::Fenced { lang: "console".into(), body: rejection },
    );

    md.step("After: the original proposal is intact");
    md.check("proposal_id", 1u16, proposal_state(&svm, &proposal).proposal_id);
}

#[test]
fn test_create_proposal_invalid_multisig_owner() {
    let mut md = Report::new(
        "CreateProposal: foreign multisig account is rejected",
        "A funded system-owned account stands in for the multisig; the program \
         must reject an account it does not own.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);

    md.step("Action: create a proposal against FakeMultisig (system-owned) → must fail");
    let fake_multisig = svm.actor("FakeMultisig", 1_000_000);
    let (proposal, _) = proposal_pda(&fake_multisig.pubkey(), 0);
    let ix = create_proposal_ix(
        &world.payer,
        proposal,
        fake_multisig.pubkey(),
        0,
        0,
        ProposalType::Cpi as u8,
    );
    let rejection = send_err(&mut svm, ix, &[&world.payer]);
    md.block(
        "rejection",
        MarkdownBlock::Fenced { lang: "console".into(), body: rejection },
    );

    md.step("After: no proposal account was created");
    md.check("proposal account exists", false, svm.get_account(&proposal).is_some());
}

#[test]
fn test_create_proposal_invalid_instruction_data() {
    let mut md = Report::new(
        "CreateProposal: malformed data is rejected",
        "The instruction carries the bare discriminator with the args missing \
         entirely; the handler's data parse must fail before any account is \
         touched.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 3);

    md.step("Setup: initialize the multisig");
    init_multisig(&mut svm, &world, 1, &[], &[]);

    md.step("Action: send the discriminator with no args → must fail");
    let (proposal, _) = proposal_pda(&world.multisig, 0);
    let ix = create_proposal_ix_with_data(&world.payer, proposal, world.multisig, vec![2]);
    let rejection = send_err(&mut svm, ix, &[&world.payer]);
    md.block(
        "rejection",
        MarkdownBlock::Fenced { lang: "console".into(), body: rejection },
    );

    md.step("After: no proposal account was created");
    md.check("proposal account exists", false, svm.get_account(&proposal).is_some());
}

#[test]
fn test_create_proposal_wrong_proposal_pda() {
    let mut md = Report::new(
        "CreateProposal: wrong proposal PDA is rejected",
        "The passed account is a PDA derived without the primary seed, while \
         the data says seed 0; the program's own derivation cannot match this \
         address, so the create must fail.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 4);

    md.step("Setup: initialize the multisig");
    init_multisig(&mut svm, &world, 1, &[], &[]);

    md.step("Action: create against a PDA derived without the seed → must fail");
    let (wrong_proposal, _) = litesvm_utils::Pubkey::find_program_address(
        &[b"proposal", world.multisig.as_ref()],
        &program_id(),
    );
    let ix = create_proposal_ix(
        &world.payer,
        wrong_proposal,
        world.multisig,
        0,
        0,
        ProposalType::Cpi as u8,
    );
    let rejection = send_err(&mut svm, ix, &[&world.payer]);
    md.block(
        "rejection",
        MarkdownBlock::Fenced { lang: "console".into(), body: rejection },
    );

    md.step("After: nothing was created at the mismatched address");
    md.check("account exists at wrong PDA", false, svm.get_account(&wrong_proposal).is_some());
}

#[test]
fn test_create_proposal_non_admin_member() {
    let mut md = Report::new(
        "CreateProposal: a normal member may not propose",
        "The roster has one admin and one normal member; a normal member may \
         vote but not propose, so a create signed by Member:1 must fail.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 5);
    let admin_1 = svm.actor("Admin:1", FUND);
    let member_1 = svm.actor("Member:1", FUND);

    md.step("Setup: initialize with admin [Admin:1] and member [Member:1]");
    init_multisig(&mut svm, &world, 1, &[admin_1.pubkey()], &[member_1.pubkey()]);

    md.step("Action: Member:1 tries to create a proposal → must fail");
    let (proposal, _) = proposal_pda(&world.multisig, 0);
    let ix = create_proposal_ix(
        &member_1,
        proposal,
        world.multisig,
        0,
        0,
        ProposalType::Cpi as u8,
    );
    let rejection = send_err(&mut svm, ix, &[&member_1]);
    md.block(
        "rejection",
        MarkdownBlock::Fenced { lang: "console".into(), body: rejection },
    );

    md.step("After: no proposal account was created");
    md.check("proposal account exists", false, svm.get_account(&proposal).is_some());
}
