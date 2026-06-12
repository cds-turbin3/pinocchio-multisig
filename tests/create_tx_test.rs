//! CreateTransaction: the buffer round-trip (partial, full, empty) and the
//! double-create rejection. The raw-byte assertions in the first test pin the
//! on-chain layout contract: index at 0, size at 8, buffer at 10, bump at 522.

use litesvm_utils::{Report, TestSVM};
use pinocchio_multisig::instructions::CreateTransactionIxData;

mod common;
use common::*;

#[test]
fn test_create_transaction() {
    let mut md = Report::new(
        "CreateTransaction: buffer round-trip",
        "The transaction account stores a 512-byte instruction buffer plus its \
         logical size; bytes past `buffer_size` stay zeroed.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);

    md.step("Action: payer creates a transaction holding 100 bytes of 0x01");
    let transaction = create_transaction(&mut svm, &world.payer, 1, 10, &[1u8; 100]);

    md.step("After: the account data pins the layout contract");
    let data = svm
        .get_account(&transaction)
        .expect("transaction account exists")
        .data;
    assert!(!data.is_empty());

    let tx_index = u64::from_le_bytes(data[0..8].try_into().unwrap());
    let buf_size = u16::from_le_bytes(data[8..10].try_into().unwrap());
    md.check("transaction_index", 1u64, tx_index);
    md.check("buffer_size", 100u16, buf_size);

    // The first 100 buffer bytes are the payload; the rest must be zero.
    assert!(data[10..110].iter().all(|&b| b == 1));
    assert!(data[110..522].iter().all(|&b| b == 0));
}

#[test]
fn test_create_transaction_max_buffer() {
    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);

    let transaction = create_transaction(&mut svm, &world.payer, 2, 20, &[0xFF; 512]);

    let data = svm
        .get_account(&transaction)
        .expect("transaction account exists")
        .data;
    assert!(!data.is_empty());
    let buf_size = u16::from_le_bytes(data[8..10].try_into().unwrap());
    assert_eq!(buf_size, 512);
    assert!(data[10..522].iter().all(|&b| b == 0xFF));
}

#[test]
fn test_create_transaction_empty_buffer() {
    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);

    let transaction = create_transaction(&mut svm, &world.payer, 3, 30, &[]);

    let data = svm
        .get_account(&transaction)
        .expect("transaction account exists")
        .data;
    assert!(!data.is_empty());
    let buf_size = u16::from_le_bytes(data[8..10].try_into().unwrap());
    assert_eq!(buf_size, 0);
}

#[test]
fn test_create_transaction_account_already_initialized() {
    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);

    // First create succeeds (via the verb)...
    let transaction = create_transaction(&mut svm, &world.payer, 4, 40, &[0xAB; 50]);

    // ...the identical create must fail against the existing account.
    let mut tx_buffer = [0u8; 512];
    tx_buffer[..50].copy_from_slice(&[0xAB; 50]);
    let args = CreateTransactionIxData {
        transaction_index: 4,
        primary_seed: 40,
        tx_buffer,
        buffer_size: 50,
    };
    let ix = create_transaction_ix(&world.payer, transaction, &args);
    send_err(&mut svm, ix, &[&world.payer]);
}
