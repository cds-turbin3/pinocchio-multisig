//! CreateProposal: the happy path plus the rejection catalog (uninitialized
//! multisig, duplicate proposal, foreign "multisig" account, malformed data,
//! wrong PDA, non-admin creator).

use litesvm_utils::{Report, Signer, TestSVM};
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
    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);

    // No init_multisig: the multisig PDA has no account behind it.
    let (proposal, _) = proposal_pda(&world.multisig, 0);
    let ix = create_proposal_ix(
        &world.payer,
        proposal,
        world.multisig,
        0,
        0,
        ProposalType::Cpi as u8,
    );
    send_err(&mut svm, ix, &[&world.payer]);
}

#[test]
fn test_create_proposal_account_already_exists() {
    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);
    init_multisig(&mut svm, &world, 2, &[], &[]);

    // First create succeeds...
    let (proposal, _) = create_proposal(&mut svm, &world, &world.payer, 1, ProposalType::Cpi as u8);

    // ...the identical create against the now-existing account must fail.
    let ix = create_proposal_ix(
        &world.payer,
        proposal,
        world.multisig,
        FAR_EXPIRY,
        1,
        ProposalType::Cpi as u8,
    );
    send_err(&mut svm, ix, &[&world.payer]);
}

#[test]
fn test_create_proposal_invalid_multisig_owner() {
    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);

    // A funded system-owned account standing in for the multisig: the program
    // must reject it as not its own.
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
    send_err(&mut svm, ix, &[&world.payer]);
}

#[test]
fn test_create_proposal_invalid_instruction_data() {
    let mut svm = backend();
    let world = multisig_world(&mut svm, 3);
    init_multisig(&mut svm, &world, 1, &[], &[]);

    // Discriminator only: the args are missing entirely.
    let (proposal, _) = proposal_pda(&world.multisig, 0);
    let ix = create_proposal_ix_with_data(&world.payer, proposal, world.multisig, vec![2]);
    send_err(&mut svm, ix, &[&world.payer]);
}

#[test]
fn test_create_proposal_wrong_proposal_pda() {
    let mut svm = backend();
    let world = multisig_world(&mut svm, 4);
    init_multisig(&mut svm, &world, 1, &[], &[]);

    // Derive a "proposal" PDA without the primary seed: the data says seed 0,
    // so the program's own derivation cannot match this address.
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
    send_err(&mut svm, ix, &[&world.payer]);
}

#[test]
fn test_create_proposal_non_admin_member() {
    let mut svm = backend();
    let world = multisig_world(&mut svm, 5);
    let admin_1 = svm.actor("Admin:1", FUND);
    let member_1 = svm.actor("Member:1", FUND);
    init_multisig(&mut svm, &world, 1, &[admin_1.pubkey()], &[member_1.pubkey()]);

    // A normal member may vote but not propose.
    let (proposal, _) = proposal_pda(&world.multisig, 0);
    let ix = create_proposal_ix(
        &member_1,
        proposal,
        world.multisig,
        0,
        0,
        ProposalType::Cpi as u8,
    );
    send_err(&mut svm, ix, &[&member_1]);
}
