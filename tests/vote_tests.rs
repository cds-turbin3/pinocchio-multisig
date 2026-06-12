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
    let mut svm = backend();
    let w = vote_world(&mut svm);

    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 0);

    let state = proposal_state(&svm, &w.proposal);
    assert_eq!(state.yes_votes, 0);
    assert_eq!(state.no_votes, 1);

    let voters = proposal_voters(&svm, &w.proposal);
    assert_eq!(voters.len(), 1);
    assert_eq!(voters[0], w.admin_1.pubkey().to_bytes());
}

#[test]
fn test_change_vote_from_yes_to_no() {
    let mut svm = backend();
    let w = vote_world(&mut svm);

    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 1);
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 0);

    let state = proposal_state(&svm, &w.proposal);
    assert_eq!(state.yes_votes, 0);
    assert_eq!(state.no_votes, 1);

    // A changed vote must not duplicate the voter.
    let voters = proposal_voters(&svm, &w.proposal);
    assert_eq!(voters.len(), 1);
    assert_eq!(voters[0], w.admin_1.pubkey().to_bytes());
}

#[test]
fn test_change_vote_from_no_to_yes() {
    let mut svm = backend();
    let w = vote_world(&mut svm);

    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 0);
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 1);

    let state = proposal_state(&svm, &w.proposal);
    assert_eq!(state.yes_votes, 1);
    assert_eq!(state.no_votes, 0);

    let voters = proposal_voters(&svm, &w.proposal);
    assert_eq!(voters.len(), 1);
    assert_eq!(voters[0], w.admin_1.pubkey().to_bytes());
}

#[test]
fn test_multiple_votes_yes_then_no() {
    let mut svm = backend();
    let w = vote_world(&mut svm);

    // Both admins vote yes.
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 1);
    vote(&mut svm, &w.world, &w.admin_2, w.proposal, w.proposal_bump, 1);

    let state = proposal_state(&svm, &w.proposal);
    assert_eq!(state.yes_votes, 2);
    assert_eq!(state.no_votes, 0);

    // Admin:1 flips to no: counters split, and the changed voter is
    // re-appended at the roster's end.
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 0);

    let state = proposal_state(&svm, &w.proposal);
    assert_eq!(state.yes_votes, 1);
    assert_eq!(state.no_votes, 1);

    let voters = proposal_voters(&svm, &w.proposal);
    assert_eq!(voters.len(), 2);
    assert_eq!(voters[0], w.admin_2.pubkey().to_bytes());
    assert_eq!(voters[1], w.admin_1.pubkey().to_bytes());
}

#[test]
fn test_multiple_votes_no_then_yes() {
    let mut svm = backend();
    let w = vote_world(&mut svm);

    // Both admins vote no, then Admin:1 flips to yes.
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 0);
    vote(&mut svm, &w.world, &w.admin_2, w.proposal, w.proposal_bump, 0);
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 1);

    let state = proposal_state(&svm, &w.proposal);
    assert_eq!(state.yes_votes, 1);
    assert_eq!(state.no_votes, 1);

    let voters = proposal_voters(&svm, &w.proposal);
    assert_eq!(voters.len(), 2);
    assert_eq!(voters[0], w.admin_1.pubkey().to_bytes());
    assert_eq!(voters[1], w.admin_2.pubkey().to_bytes());
}

#[test]
fn test_vote_alternating_pattern() {
    let mut svm = backend();
    let w = vote_world(&mut svm);

    // Admin:1 alternates yes/no/yes/no; each helper send gets a fresh
    // blockhash, so the identical resends need no special handling.
    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 1);
    let state = proposal_state(&svm, &w.proposal);
    assert_eq!((state.yes_votes, state.no_votes), (1, 0));

    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 0);
    let state = proposal_state(&svm, &w.proposal);
    assert_eq!((state.yes_votes, state.no_votes), (0, 1));

    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 1);
    let state = proposal_state(&svm, &w.proposal);
    assert_eq!((state.yes_votes, state.no_votes), (1, 0));

    vote(&mut svm, &w.world, &w.admin_1, w.proposal, w.proposal_bump, 0);
    let state = proposal_state(&svm, &w.proposal);
    assert_eq!((state.yes_votes, state.no_votes), (0, 1));

    let voters = proposal_voters(&svm, &w.proposal);
    assert_eq!(voters.len(), 1);
    assert_eq!(voters[0], w.admin_1.pubkey().to_bytes());
}
