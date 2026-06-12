//! ExecuteTransaction: replaying a buffered instruction against the multisig
//! itself (member and config updates) and against a foreign program (a System
//! transfer CPI).
//!
//! Every scenario runs with `min_threshold: 0`, mirroring the original suite:
//! execution needs no votes, so these tests exercise the execute path in
//! isolation from the voting rules.

use litesvm_utils::{Report, Signer, TestSVM};
use pinocchio_multisig::state::ProposalType;

mod common;
use common::*;

#[test]
fn test_execute_transaction_update_member() {
    let mut md = Report::new(
        "ExecuteTransaction: the member roster lifecycle",
        "Add a normal member, remove them, promote a new admin, and remove \
         admins, checking after each step that the roster keeps its invariant: \
         admins occupy the low indices, normal members are appended after, and \
         removing an admin swaps the last admin into the hole before \
         left-shifting the normal members.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);
    let admin_1 = svm.actor("Admin:1", FUND);
    let admin_2 = svm.actor("Admin:2", FUND);
    let member_1 = svm.actor("Member:1", FUND);
    let admin_3 = svm.actor("Admin:3", FUND);
    let member_2 = svm.actor("Member:2", FUND);

    md.step("Setup: multisig of two admins, threshold 0 (no votes needed to execute)");
    init_multisig(&mut svm, &world, 0, &[admin_1.pubkey(), admin_2.pubkey()], &[]);

    md.step("Add Member:1 as a normal member");
    let (proposal, _) =
        create_proposal(&mut svm, &world, &admin_1, 1, ProposalType::UpdateMember as u8);
    let buffer = update_member_buffer(1, &member_1.pubkey(), 0);
    let transaction = create_transaction(&mut svm, &world.payer, 0, 10, &buffer);
    execute_transaction(&mut svm, &world, proposal, transaction);

    let state = multisig_state(&svm, &world);
    md.check("num_members after add", 3u8, state.num_members);
    md.check("admin_counter unchanged", 2u8, state.admin_counter);
    md.check("roster[0] is Admin:1", admin_1.pubkey().to_bytes(), member_at(&svm, &world, 0).pubkey);
    md.check("roster[1] is Admin:2", admin_2.pubkey().to_bytes(), member_at(&svm, &world, 1).pubkey);
    md.check("roster[2] is Member:1 (appended)", member_1.pubkey().to_bytes(), member_at(&svm, &world, 2).pubkey);

    md.step("Remove Member:1 again");
    let (proposal, _) =
        create_proposal(&mut svm, &world, &admin_1, 2, ProposalType::UpdateMember as u8);
    let buffer = update_member_buffer(2, &member_1.pubkey(), 0);
    let transaction = create_transaction(&mut svm, &world.payer, 1, 20, &buffer);
    execute_transaction(&mut svm, &world, proposal, transaction);

    md.check("num_members after remove", 2u8, multisig_state(&svm, &world).num_members);

    md.step("Promote Admin:3 (a new admin slots in after the existing admins)");
    let (proposal, _) =
        create_proposal(&mut svm, &world, &admin_1, 5, ProposalType::UpdateMember as u8);
    let buffer = update_member_buffer(1, &admin_3.pubkey(), 1);
    let transaction = create_transaction(&mut svm, &world.payer, 2, 50, &buffer);
    execute_transaction(&mut svm, &world, proposal, transaction);

    let state = multisig_state(&svm, &world);
    md.check("num_members after admin add", 3u8, state.num_members);
    md.check("admin_counter after admin add", 3u8, state.admin_counter);
    md.check("roster[2] is Admin:3", admin_3.pubkey().to_bytes(), member_at(&svm, &world, 2).pubkey);

    md.step("Add Member:2, so admin removal has a normal member to left-shift");
    let (proposal, _) =
        create_proposal(&mut svm, &world, &admin_1, 7, ProposalType::UpdateMember as u8);
    let buffer = update_member_buffer(1, &member_2.pubkey(), 0);
    let transaction = create_transaction(&mut svm, &world.payer, 3, 70, &buffer);
    execute_transaction(&mut svm, &world, proposal, transaction);

    md.step("Remove the first admin (Admin:1): last admin swaps into the hole");
    let (proposal, _) =
        create_proposal(&mut svm, &world, &admin_1, 6, ProposalType::UpdateMember as u8);
    let buffer = update_member_buffer(2, &admin_1.pubkey(), 0);
    let transaction = create_transaction(&mut svm, &world.payer, 4, 60, &buffer);
    execute_transaction(&mut svm, &world, proposal, transaction);

    let state = multisig_state(&svm, &world);
    md.check("num_members after admin removal", 3u8, state.num_members);
    md.check("admin_counter after admin removal", 2u8, state.admin_counter);
    md.check("roster[0] is Admin:3 (swapped to front)", admin_3.pubkey().to_bytes(), member_at(&svm, &world, 0).pubkey);
    md.check("roster[1] is Admin:2", admin_2.pubkey().to_bytes(), member_at(&svm, &world, 1).pubkey);
    md.check("roster[2] is Member:2 (left-shifted)", member_2.pubkey().to_bytes(), member_at(&svm, &world, 2).pubkey);

    md.step("Remove Admin:3 too (proposal created by Admin:2 this time)");
    let (proposal, _) =
        create_proposal(&mut svm, &world, &admin_2, 18, ProposalType::UpdateMember as u8);
    let buffer = update_member_buffer(2, &admin_3.pubkey(), 0);
    let transaction = create_transaction(&mut svm, &world.payer, 5, 80, &buffer);
    execute_transaction(&mut svm, &world, proposal, transaction);

    let state = multisig_state(&svm, &world);
    md.check("num_members at the end", 2u8, state.num_members);
    md.check("admin_counter at the end", 1u8, state.admin_counter);
    md.check("roster[0] is Admin:2 (sole admin)", admin_2.pubkey().to_bytes(), member_at(&svm, &world, 0).pubkey);
    md.check("roster[1] is Member:2", member_2.pubkey().to_bytes(), member_at(&svm, &world, 1).pubkey);
}

#[test]
fn test_execute_transaction_update_threshold() {
    let mut md = Report::new(
        "ExecuteTransaction: raise the min threshold",
        "An UpdateMultisig transaction with update_type 1 buffers a new \
         min_threshold; executing it must write 3 into the config.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);
    let admin_1 = svm.actor("Admin:1", FUND);
    let admin_2 = svm.actor("Admin:2", FUND);

    md.step("Setup: multisig of two admins, threshold 0 (no votes needed to execute)");
    init_multisig(&mut svm, &world, 0, &[admin_1.pubkey(), admin_2.pubkey()], &[]);

    md.step("Action: buffer update_type 1 (min_threshold 3) and execute");
    let (proposal, _) =
        create_proposal(&mut svm, &world, &admin_1, 1, ProposalType::UpdateMultisig as u8);
    let buffer = update_multisig_buffer(1, 0, 3);
    let transaction = create_transaction(&mut svm, &world.payer, 0, 10, &buffer);
    execute_transaction(&mut svm, &world, proposal, transaction);

    md.step("After: the config records the new threshold");
    md.check("min_threshold", 3u8, multisig_state(&svm, &world).min_threshold);
}

#[test]
fn test_execute_transaction_update_spending_limit() {
    let mut md = Report::new(
        "ExecuteTransaction: set the spending limit",
        "An UpdateMultisig transaction with update_type 2 buffers a spending \
         limit of 1 SOL; executing it must write the limit into the config.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);
    let admin_1 = svm.actor("Admin:1", FUND);
    let admin_2 = svm.actor("Admin:2", FUND);

    md.step("Setup: multisig of two admins, threshold 0 (no votes needed to execute)");
    init_multisig(&mut svm, &world, 0, &[admin_1.pubkey(), admin_2.pubkey()], &[]);

    md.step("Action: buffer update_type 2 (spending limit 1 SOL) and execute");
    let (proposal, _) =
        create_proposal(&mut svm, &world, &admin_1, 2, ProposalType::UpdateMultisig as u8);
    let buffer = update_multisig_buffer(2, 1_000_000_000, 0);
    let transaction = create_transaction(&mut svm, &world.payer, 0, 20, &buffer);
    execute_transaction(&mut svm, &world, proposal, transaction);

    md.step("After: the config records the new limit");
    md.check("spending_limit", 1_000_000_000u64, multisig_state(&svm, &world).spending_limit);
}

#[test]
fn test_execute_transaction_update_stale_transaction_index() {
    let mut md = Report::new(
        "ExecuteTransaction: set the stale transaction index",
        "An UpdateMultisig transaction with update_type 3 buffers a stale \
         transaction index of 100; executing it must write the index into \
         the config.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);
    let admin_1 = svm.actor("Admin:1", FUND);
    let admin_2 = svm.actor("Admin:2", FUND);

    md.step("Setup: multisig of two admins, threshold 0 (no votes needed to execute)");
    init_multisig(&mut svm, &world, 0, &[admin_1.pubkey(), admin_2.pubkey()], &[]);

    md.step("Action: buffer update_type 3 (stale index 100) and execute");
    let (proposal, _) =
        create_proposal(&mut svm, &world, &admin_1, 3, ProposalType::UpdateMultisig as u8);
    let buffer = update_multisig_buffer(3, 100, 0);
    let transaction = create_transaction(&mut svm, &world.payer, 0, 30, &buffer);
    execute_transaction(&mut svm, &world, proposal, transaction);

    md.step("After: the config records the new stale index");
    md.check("stale_transaction_index", 100u64, multisig_state(&svm, &world).stale_transaction_index);
}

#[test]
fn test_execute_transaction_cpi_call() {
    let mut md = Report::new(
        "ExecuteTransaction: System transfer via CPI",
        "A Cpi-type transaction buffers a foreign instruction (System transfer \
         of 0.05 SOL); execute replays it with the trailing accounts, and the \
         multisig's transaction index advances.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);
    let admin_1 = svm.actor("Admin:1", FUND);
    let admin_2 = svm.actor("Admin:2", FUND);
    init_multisig(&mut svm, &world, 0, &[admin_1.pubkey(), admin_2.pubkey()], &[]);

    let source = svm.actor("Source", 1_000_000_000);
    let destination = svm.actor("Destination", 100_000_000);

    md.step("Setup: buffer a System transfer of 50_000_000 lamports, Source -> Destination");
    let (proposal, _) = create_proposal(&mut svm, &world, &admin_1, 4, ProposalType::Cpi as u8);
    let buffer = system_transfer_buffer(50_000_000);
    let transaction = create_transaction(&mut svm, &world.payer, 0, 40, &buffer);

    let source_before = svm.get_account(&source.pubkey()).unwrap().lamports;
    let dest_before = svm.get_account(&destination.pubkey()).unwrap().lamports;

    md.step("Action: execute with the transfer's accounts trailing (Source signs)");
    let ix = execute_transaction_ix(
        &world,
        proposal,
        transaction,
        &[
            solana_instruction::AccountMeta::new(source.pubkey(), true),
            solana_instruction::AccountMeta::new(destination.pubkey(), false),
        ],
    );
    send_ok(&mut svm, ix, &[&world.payer, &source]);

    md.step("After: exactly 0.05 SOL moved, and the transaction index advanced");
    let source_after = svm.get_account(&source.pubkey()).unwrap().lamports;
    let dest_after = svm.get_account(&destination.pubkey()).unwrap().lamports;

    md.check("source debited exactly", 50_000_000u64, source_before - source_after);
    md.check("destination credited exactly", 50_000_000u64, dest_after - dest_before);
    md.check("transaction_index advanced", 1u64, multisig_state(&svm, &world).transaction_index);
}
