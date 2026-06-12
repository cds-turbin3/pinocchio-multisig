//! Vote: first votes, vote changes, and the voter roster.
//!
//! The proposal account holds packed counters (`yes_votes` / `no_votes`) plus
//! a roster of 32-byte voter pubkeys appended after the header; a changed
//! vote must move the counter without duplicating the voter.

use litesvm_utils::{Keypair, LiteSvmBackend, Pubkey, Report, Signer, TestSVM};
use pinocchio_multisig::state::ProposalType;

mod common;
use common::*;

/// The standing cast for every vote scenario: a multisig of two admins
/// (threshold 2) with one live proposal created by Admin:1.
struct VoteWorld {
    world: MultisigWorld,
    admin_1: Keypair,
    admin_2: Keypair,
    proposal: Pubkey,
    proposal_bump: u8,
}

fn vote_world(svm: &mut LiteSvmBackend) -> VoteWorld {
    let world = multisig_world(svm, 0);
    let admin_1 = svm.actor("Admin:1", FUND);
    let admin_2 = svm.actor("Admin:2", FUND);
    init_multisig(svm, &world, 2, &[admin_1.pubkey(), admin_2.pubkey()], &[]);
    let (proposal, proposal_bump) =
        create_proposal(svm, &world, &admin_1, 0, ProposalType::Cpi as u8);
    VoteWorld { world, admin_1, admin_2, proposal, proposal_bump }
}

#[test]
fn test_first_vote_yes() {
    let mut md = Report::new(
        "Vote: first yes vote",
        "A first vote increments the matching counter and appends the voter \
         to the roster after the proposal header.",
    );

    let mut svm = backend();
    let w = vote_world(&mut svm);

    md.step("Action: Admin:1 votes yes");
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 1);

    md.step("After: counters and roster");
    let state = proposal_state(&svm, &w.proposal);
    md.check("yes_votes", 1u8, state.yes_votes);
    md.check("no_votes", 0u8, state.no_votes);

    let voters = proposal_voters(&svm, &w.proposal);
    md.check("roster length", 1usize, voters.len());
    md.check("roster[0] is Admin:1", w.admin_1.pubkey().to_bytes(), voters[0]);
}

#[test]
fn test_first_vote_no() {
    let mut md = Report::new(
        "Vote: first no vote",
        "The mirror of the first-yes case: a first no vote increments \
         no_votes, leaves yes_votes at zero, and appends the voter once.",
    );

    let mut svm = backend();
    let w = vote_world(&mut svm);

    md.step("Action: Admin:1 votes no");
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 0);

    md.step("After: counters and roster");
    let state = proposal_state(&svm, &w.proposal);
    md.check("yes_votes", 0u8, state.yes_votes);
    md.check("no_votes", 1u8, state.no_votes);

    let voters = proposal_voters(&svm, &w.proposal);
    md.check("roster length", 1usize, voters.len());
    md.check("roster[0] is Admin:1", w.admin_1.pubkey().to_bytes(), voters[0]);
}

#[test]
fn test_change_vote_from_yes_to_no() {
    let mut md = Report::new(
        "Vote: changing yes to no",
        "A changed vote moves the counter from one side to the other without \
         duplicating the voter in the roster.",
    );

    let mut svm = backend();
    let w = vote_world(&mut svm);

    md.step("Action: Admin:1 votes yes, then flips to no");
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 1);
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 0);

    md.step("After: the counter moved, the roster did not grow");
    let state = proposal_state(&svm, &w.proposal);
    md.check("yes_votes", 0u8, state.yes_votes);
    md.check("no_votes", 1u8, state.no_votes);

    let voters = proposal_voters(&svm, &w.proposal);
    md.check("roster length (no duplicate)", 1usize, voters.len());
    md.check("roster[0] is Admin:1", w.admin_1.pubkey().to_bytes(), voters[0]);
}

#[test]
fn test_change_vote_from_no_to_yes() {
    let mut md = Report::new(
        "Vote: changing no to yes",
        "The mirror flip: no then yes lands on yes_votes 1 / no_votes 0, with \
         the voter recorded exactly once.",
    );

    let mut svm = backend();
    let w = vote_world(&mut svm);

    md.step("Action: Admin:1 votes no, then flips to yes");
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 0);
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 1);

    md.step("After: the counter moved, the roster did not grow");
    let state = proposal_state(&svm, &w.proposal);
    md.check("yes_votes", 1u8, state.yes_votes);
    md.check("no_votes", 0u8, state.no_votes);

    let voters = proposal_voters(&svm, &w.proposal);
    md.check("roster length (no duplicate)", 1usize, voters.len());
    md.check("roster[0] is Admin:1", w.admin_1.pubkey().to_bytes(), voters[0]);
}

#[test]
fn test_multiple_votes_yes_then_no() {
    let mut md = Report::new(
        "Vote: two yes votes, then one flips to no",
        "Both admins vote yes, then Admin:1 flips: the counters split 1/1, \
         and the changed voter is re-appended at the roster's end (the \
         roster orders by most recent vote, not first vote).",
    );

    let mut svm = backend();
    let w = vote_world(&mut svm);

    md.step("Action: both admins vote yes");
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 1);
    vote(&mut svm, &w.world, &w.admin_2, w.proposal, w.proposal_bump, 1);

    let state = proposal_state(&svm, &w.proposal);
    md.check("yes_votes after both", 2u8, state.yes_votes);
    md.check("no_votes after both", 0u8, state.no_votes);

    md.step("Action: Admin:1 flips to no");
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 0);

    md.step("After: counters split, roster reordered");
    let state = proposal_state(&svm, &w.proposal);
    md.check("yes_votes", 1u8, state.yes_votes);
    md.check("no_votes", 1u8, state.no_votes);

    let voters = proposal_voters(&svm, &w.proposal);
    md.check("roster length", 2usize, voters.len());
    md.check("roster[0] is Admin:2", w.admin_2.pubkey().to_bytes(), voters[0]);
    md.check("roster[1] is Admin:1 (re-appended)", w.admin_1.pubkey().to_bytes(), voters[1]);
}

#[test]
fn test_multiple_votes_no_then_yes() {
    let mut md = Report::new(
        "Vote: two no votes, then one flips to yes",
        "The mirror of the yes-then-no case, with one wrinkle: Admin:1 is \
         both the first voter and the flipper, so the roster order ends up \
         [Admin:1, Admin:2] rather than reversed.",
    );

    let mut svm = backend();
    let w = vote_world(&mut svm);

    md.step("Action: both admins vote no, then Admin:1 flips to yes");
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 0);
    vote(&mut svm, &w.world, &w.admin_2, w.proposal, w.proposal_bump, 0);
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 1);

    md.step("After: counters split 1/1");
    let state = proposal_state(&svm, &w.proposal);
    md.check("yes_votes", 1u8, state.yes_votes);
    md.check("no_votes", 1u8, state.no_votes);

    let voters = proposal_voters(&svm, &w.proposal);
    md.check("roster length", 2usize, voters.len());
    md.check("roster[0] is Admin:1", w.admin_1.pubkey().to_bytes(), voters[0]);
    md.check("roster[1] is Admin:2", w.admin_2.pubkey().to_bytes(), voters[1]);
}

#[test]
fn test_vote_alternating_pattern() {
    let mut md = Report::new(
        "Vote: alternating yes/no/yes/no",
        "Admin:1 alternates four times; each flip must move exactly one \
         counter, and the roster must end with the voter recorded exactly \
         once. Each helper send gets a fresh blockhash, so the identical \
         resends need no special handling.",
    );

    let mut svm = backend();
    let w = vote_world(&mut svm);

    md.step("Action: Admin:1 votes yes, no, yes, no, checking the counters after each");
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 1);
    let state = proposal_state(&svm, &w.proposal);
    md.check("(yes, no) after vote 1", (1u8, 0u8), (state.yes_votes, state.no_votes));

    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 0);
    let state = proposal_state(&svm, &w.proposal);
    md.check("(yes, no) after vote 2", (0u8, 1u8), (state.yes_votes, state.no_votes));

    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 1);
    let state = proposal_state(&svm, &w.proposal);
    md.check("(yes, no) after vote 3", (1u8, 0u8), (state.yes_votes, state.no_votes));

    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 0);
    let state = proposal_state(&svm, &w.proposal);
    md.check("(yes, no) after vote 4", (0u8, 1u8), (state.yes_votes, state.no_votes));

    md.step("After: the roster holds the voter exactly once");
    let voters = proposal_voters(&svm, &w.proposal);
    md.check("roster length", 1usize, voters.len());
    md.check("roster[0] is Admin:1", w.admin_1.pubkey().to_bytes(), voters[0]);
}
