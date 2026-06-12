# Scandals

This document catalogs the contract violations ("scandals") I found in the
multisig program, and shows how each one is reproduced as a narrative test using
the anchor-litesvm layer. The point is twofold: to put the defects on the
record, and to demonstrate what the testing library is good for. A scandal is
easiest to believe when you can watch the real instructions produce it and read
the result back in plain prose.

What's a **scandal**, I hear you asking. It is a broken invariant among actors:
behavior the multisig contract should forbid, or two code paths that should
agree about the state of the world but don't. It is not a test of intended
behavior; every scandal below is a defect. (The happy-path suites,
`vote_tests.rs`, `exec_tx_test.rs`, and friends, cover what the program is
supposed to do. This file covers what it actually does when you push on the
seams.)

Each scandal is demonstrated by a test in `tests/scandals_test.rs`. Running it
emits a Markdown report (the narrative: "here is the setup, here is the action,
here is the broken invariant"), so the report is a build artifact you can diff
against the contract's promises. The four reports are committed right next to
this file in the `scandals/` folder; the "How to reproduce" section at the end
shows how to regenerate them. I reference each report by filename in its
"Demonstration" line below.

**Scope.** This is an analysis of the test program as it stands at this commit.
I am cataloging defects and reproducing them; I am not fixing them (each
scandal ends with a sketch of the fix). I also make no claim that this list is
exhaustive; it is the set I could reproduce cleanly and narrate faithfully.

## The cast and the contract

The actors are a payer, a set of members (some of whom are admins), and the PDAs
the program owns (the multisig config, its treasury, proposals, and
transactions). The contract a multisig is supposed to honor is roughly:

1. A buffered transaction executes only after it clears the configured approval
   threshold (the "M of N" promise).
2. The people who can approve and execute are the members and admins, nobody
   else.
3. The vote tally means what it says.

Three of the four scandals below break promise 1 or 2 outright; the fourth
corrupts the tally promise 3 rests on. And most of them trace back to a single
root cause, so let me establish that first.

## The root cause: `ProposalState` has two layouts

Here is the structure (`src/state/proposal.rs:6`):

```rust
#[repr(C)]
pub struct ProposalState {
    pub proposal_id: u16,
    pub expiry: u64,
    pub created_time: u64,
    pub status: ProposalStatus,
    pub tx_type: ProposalType,
    pub bump: u8,
    pub yes_votes: u8,
    pub no_votes: u8,
    pub _padding: [u8; 3],
}
```

The struct derives `#[repr(C)]`, so when the program reads it through a pointer
cast (`from_account_info` at `proposal.rs:24` is `&mut *(ptr as *mut Self)`), the
fields land at their C-ABI offsets, with padding inserted to satisfy each
field's alignment. But the program also hand-writes a `from_bytes` /`to_bytes`
pair (`proposal.rs:55` and `:77`) that packs the same fields with no alignment
gaps. These are two different physical layouts of the same logical record, and
they disagree about where everything past `proposal_id` lives:

| field          | packed offset (`to_bytes`) | repr(C) offset (pointer cast) |
| -------------- | -------------------------- | ----------------------------- |
| `proposal_id`  | 0..2                       | 0..2                          |
| (padding)      | none                       | 2..8 (align `u64`)            |
| `expiry`       | 2..10                      | 8..16                         |
| `created_time` | 10..18                     | 16..24                        |
| `status`       | 18                         | 24                            |
| `tx_type`      | 19                         | 25                            |
| `bump`         | 20                         | 26                            |
| `yes_votes`    | 21                         | 27                            |
| `no_votes`     | 22                         | 28                            |

The packed form writes bytes 0 through 25 and leaves 26 through 31 untouched
(zero). So the repr(C) `bump`, `yes_votes`, and `no_votes` (bytes 26, 27, 28)
are exactly the bytes the packed form never writes.

Now, which handler uses which layout?

| handler             | how it reads/writes `ProposalState`        |
| ------------------- | ------------------------------------------ |
| `CreateProposal`    | repr(C) pointer cast (`new()` sets fields) |
| `Vote`              | packed (`from_bytes` / `to_bytes`)         |
| `ExecuteTransaction`| repr(C) pointer cast (`from_account_info`) |

So `CreateProposal` and `ExecuteTransaction` agree with each other (both
repr(C)), and `Vote` is the odd one out. That single disagreement is the engine
behind Scandals 1, and it is why the whole execute suite is forced to run at
threshold 0 (Scandal 2). Let me take them in order of how damning they are.

## Scandal 1: a single vote makes the proposal unexecutable

**Invariant violated:** voting on a proposal should bring it closer to
execution, never sabotage it; and the vote tally one handler writes should be
the tally another handler reads.

**The violation.** `Vote` reads and writes the proposal in the packed layout
(`vote.rs:87` reads, `vote.rs:144` writes back `proposal.to_bytes()`). The
instant anyone votes, the whole header is rewritten packed, which means bytes 26
through 31 go to zero. `ExecuteTransaction` then reads the proposal as repr(C):
the first thing it does with the header is validate the PDA using
`proposal_data.bump` (`execute_transaction.rs:62`), and it reads that bump from
repr(C) byte 26, which `Vote` has just zeroed. The derived address no longer
matches the account, so execution fails with `InvalidAccountOwner` before it
ever reaches the vote-tally gate. The tally mismatch (packed byte 21 versus
repr(C) byte 27) is real too, but it is the second casualty; execution never
gets that far.

**N.B.** This is worse than "votes don't count." Votes actively brick the
proposal. A freshly created proposal with zero votes is executable (that is
Scandal 2); the same proposal becomes permanently unexecutable the moment a
single member votes, because voting corrupts the layout execute depends on.

**Demonstration:** `scandal_a_vote_bricks_execution`, report
`./scandal--a-single-vote-makes-the-proposal-unexecutable.md`.
The test creates a proposal (the real bump, 255, is stored at repr(C) byte 26),
has Admin:1 vote yes, then reads the raw account bytes back: byte 21 is 1 (the
vote, as `Vote` sees it), byte 27 is 0 (the vote, as execute sees it), and byte
26 is 0 (the bump, zeroed by the vote). Execution then fails:

```console
InstructionError(0, InvalidAccountOwner)
```

**The fix.** Pick one serialization and use it everywhere. Either drop the
hand-written packed `from_bytes`/`to_bytes` and have `Vote` go through the same
pointer cast the other handlers use, or make every handler go through the packed
form. The bug is the existence of two layouts, not either layout in isolation.

## Scandal 2: a treasury transfer executes with zero approvals

**Invariant violated:** an M-of-N multisig should not execute anything without M
approvals.

**The violation.** Two failures compound here. First, `init_multisig` validates
only `num_members >= num_admins` (`init_multisig.rs:46`); it never checks that
`min_threshold` is greater than zero, or that it is even reachable. So you can
create a multisig configured to require zero approvals, which is a contradiction
in terms. Second, the only approval gate in `ExecuteTransaction` is
`yes_votes < multisig_data.min_threshold` (`execute_transaction.rs:78`). With
`min_threshold = 0`, that gate is `0 < 0`, which is false, so it never blocks
anything. A proposal with an empty voter roster executes and moves real funds.

**Remark.** This is not a contrived configuration. It is the configuration the
entire `exec_tx_test.rs` suite is forced to use, precisely because Scandal 1
makes real votes unusable. The only way to exercise execution at all is to set
the threshold to zero and bypass voting. The test suite was already quietly
documenting this scandal; this just names it.

**Demonstration:** `scandal_execution_without_consensus`, report
`./scandal--a-treasury-transfer-executes-with-zero-approvals.md`.
A two-admin multisig is initialized at threshold 0, a CPI proposal to transfer
0.05 SOL is opened, nobody votes (the report checks `yes_votes` is 0 and the
roster is empty), and execution moves the money anyway:

```text
source debited 0.05 SOL:      50000000
destination credited 0.05 SOL: 50000000
transaction_index advanced:    1
```

The report also embeds the authority flowchart the framework renders from the
executed transaction (see "On the diagrams" below). It is worth a look here,
because the absence is the point: the picture shows every signer and every
account the program wrote, and there is no approval gate anywhere in it.

**The fix.** Reject `min_threshold == 0` in `init_multisig` (and in the
update-threshold path), and require `min_threshold <= num_admins` (or
`<= num_members`) so the threshold is always reachable. Once Scandal 1 is fixed
so votes actually count, the gate itself becomes meaningful.

## Scandal 3: an outsider finalizes a config change

**Invariant violated:** only members (and for governance changes, admins) should
be able to act on the multisig.

**The violation.** `ExecuteTransaction` authorizes the executor with exactly one
check: `payer.is_signer()` (`execute_transaction.rs:50`). It never confirms the
executor is a member, let alone an admin. The `UpdateMultisig` path it dispatches
to repeats the omission: `process_update_multisig` also checks only
`payer.is_signer()` (`update_multisig.rs:34`), and `TransactionState::execute`
forwards the executor straight through as that payer (`transaction.rs:170`). So
an account that has never been added to the multisig can be the one to finalize
a proposal, as long as some admin opened it first (and threshold 0 lets it
through, per Scandal 2).

**N.B.** The admin gate on `CreateProposal` (`create_proposal.rs:52`) means an
outsider cannot open a proposal. But execution, the moment the change actually
lands, asks nothing of who performs it beyond a signature. The authorization
checks guard the wrong door.

**Demonstration:** `scandal_any_signer_can_execute`, report
`./scandal--an-outsider-finalizes-a-config-change.md`. Admin:1
opens an `UpdateMultisig` proposal to set the spending limit to 1 SOL; an actor
named Outsider, who is not in the member set, executes it signing only for
themselves. The spending limit goes from 0 to 1000000000 at the hand of someone
with no membership. The embedded authority flowchart makes it vivid: the only
signer arrow into the program comes from Outsider, and that single signature is
the whole of the authorization.

**The fix.** Check the executor against the member roster in
`ExecuteTransaction` (and require admin status for governance updates, the way
`CreateProposal` already does for proposal creation).

## Scandal 4: voting no twice fabricates 255 yes votes

**Invariant violated:** the vote counters should reflect the votes actually
cast.

**The violation.** When a member who has already voted votes again, `Vote`
adjusts its `u8` counters with unchecked arithmetic: `yes_votes += 1` and
`no_votes -= 1`, or the mirror (`vote.rs:124` and `:140`). Voting no, then no
again, runs `yes_votes -= 1` while `yes_votes` is still 0. Solana's SBF release
build has overflow checks off, so this wraps to 255 rather than trapping. One
member, voting no twice, fabricates 255 phantom yes votes in the tally, and the
transaction succeeds while doing it.

**Demonstration:** `scandal_revote_underflows_the_counter`, report
`./scandal--voting-no-twice-fabricates-255-yes-votes.md`.
Admin:1 votes no (the report confirms `yes_votes` 0, `no_votes` 1), then votes
no again, and `yes_votes` reads 255.

**Remark.** On its own this looks lethal: a corrupted tally of 255 trivially
clears any sane threshold. It is defanged today only by Scandal 1, which keeps
execution reading a different byte (27) than the one this corrupts (21). Fix
Scandal 1 without fixing this, and you hand a single member a one-account path
to a passing proposal. The two defects are individually bad and jointly a trap:
fixing one in isolation makes the other exploitable.

**The fix.** Use checked or saturating arithmetic on the counters, and guard the
re-vote path so a redundant vote (same choice as before) is a no-op rather than
a counter adjustment.

## On the diagrams (what the framework draws, and where it stops)

The anchor-litesvm layer can render a transaction as Mermaid, and for the two
authority scandals (2 and 3) that is exactly the right lens, so the reports
embed it. A natural question: does any of this work for a Pinocchio program, or
is the diagram machinery Anchor-only? The answer is that it works, with two
caveats worth stating precisely (both found by actually compiling and running
it, not by reading docs).

First, the mechanics. The Mermaid renderers do not hang on the lightweight
transaction our trait-level `send` returns (that one carries only the text CPI
tree, `pretty_cpi_tree`). They hang on the richer `TransactionResult` that the
inner `LiteSVM` returns through `TransactionHelpers::send_ok(ix, signers,
&aliases)`. So the scandal tests route the executing send through
`svm.svm_mut().send_ok(...)`, build an `Aliases` table so the actors render by
name, and embed the result. The helper is `send_ok_with_diagrams` in
`tests/scandals_test.rs`.

What renders well for Pinocchio:

- **The authority flowchart** (`authority_graph_string`): signers in green, the
  program in blue, the accounts it wrote in yellow, with a "signs" or "writes"
  edge for each privileged relationship. This is the star. For Scandal 2 it
  shows Source and Payer signing the program, the program writing the multisig,
  proposal, and transaction accounts, and the funds reaching Destination, with
  no approval anywhere. For Scandal 3 it shows a lone Outsider signature driving
  a write to the multisig config.
- **The CPI sequence diagram** (`mermaid_string_with_lifelines`): the call tree
  with activation bars. For Scandal 2 it shows `ExecuteTransaction` fanning out
  into a `System: Transfer` CPI and returning. (Scandal 3 has no CPI, so its
  tree is a single uninformative arrow; the test omits it there.)

**N.B.** Two limitations surfaced when I ran it, and they are constraints (or
framework limitations, stay tuned), not Pinocchio gaps in the usual sense:

1. The top-level instruction renders as `?` in the CPI tree (you can see it in
   the Scandal 2 report: `Payer ->>+ pinocchio_multisig: ?`). The
   discriminator-to-name registry that would resolve it (the same
   `instruction_names()` the backend registers) is not threaded through the
   `send_ok` path, which accepts only an `Aliases` table. The inner `Transfer`
   resolves because the System program's instructions are well known. So the
   structure is right; the top-level label is just missing.
2. The authority *sequenceDiagram* (`authority_mermaid_string`, the variant that
   draws each `invoke_signed` PDA as its own lane) comes back empty on this
   path. That is the one diagram you might most want for a multisig (it would
   show the program signing as the treasury PDA), and it needs per-frame
   privilege facts that the bare `send_ok` path does not populate. The authority
   *flowchart* (a different method) does capture the signer-and-write structure,
   which is why the reports use it instead.

So the distinction is not "we lack the data because it is Pinocchio." The
transaction-level authority and CPI structure is fully present and renders for
our program; what is missing is (1) an instruction-name label on one path and
(2) the PDA-lane sequence view, which this particular send path leaves empty.
The account-data semantics behind Scandals 1 and 4 (the byte offsets, the
counter underflow) are a separate matter: those live below the
transaction-authority layer the diagrams model, so no diagram depicts them, and
the byte-level `check`s are the right tool there. That is true regardless of
framework; it is not a Pinocchio limitation either, just the wrong layer for a
picture.

## Summary

| # | Scandal                                  | Broken promise                  | Root cause                                  |
| - | ---------------------------------------- | ------------------------------- | ------------------------------------------- |
| 1 | A vote makes the proposal unexecutable   | Votes count; one tally          | Two `ProposalState` layouts disagree        |
| 2 | Treasury transfer with zero approvals    | M-of-N approval                 | `min_threshold = 0` allowed; gate is `< `   |
| 3 | An outsider finalizes a config change    | Only members act                | Execute checks only `payer.is_signer()`     |
| 4 | Voting no twice fabricates 255 yes votes | Tally reflects real votes       | Unchecked `u8` arithmetic on re-vote        |

Scandals 1 and 4 interlock: 1 hides 4 today, and fixing 1 alone would expose 4.
Scandals 2 and 3 also interlock: 2 is the configuration that makes 3 reachable.
That is the case for fixing them as a set rather than one at a time.

## How to reproduce

```sh
cargo test --features testing --test scandals_test
```

Every test passes, because each one asserts the scandalous behavior is exactly
what happens (a passing scandal test is a confirmed defect, not a working
feature). By default the reports land in `target/md-reports/`, alongside the
happy-path reports from the other suites. The four committed copies in this
folder are a snapshot:

- [`scandal--a-single-vote-makes-the-proposal-unexecutable.md`](./scandal--a-single-vote-makes-the-proposal-unexecutable.md)
- [`scandal--a-treasury-transfer-executes-with-zero-approvals.md`](./scandal--a-treasury-transfer-executes-with-zero-approvals.md)
- [`scandal--an-outsider-finalizes-a-config-change.md`](./scandal--an-outsider-finalizes-a-config-change.md)
- [`scandal--voting-no-twice-fabricates-255-yes-votes.md`](./scandal--voting-no-twice-fabricates-255-yes-votes.md)

To regenerate the snapshot in place, run the justfile recipe (it sets the
report writer's `MD_REPORTS_DIR` override to this folder):

```sh
just scandals
```

The contrast between "what the contract promises" and "what it does" is the
whole point; the Mermaid blocks in Scandals 2 and 3 render as diagrams on GitHub
or any Mermaid-aware viewer.
