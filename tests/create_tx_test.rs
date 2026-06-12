//! CreateTransaction: the buffer round-trip (partial, full, empty) and the
//! double-create rejection. The raw-byte assertions in the first test pin the
//! on-chain layout contract: index at 0, size at 8, buffer at 10, bump at 522.

use litesvm_utils::{MarkdownBlock, Report, TestSVM};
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
    let mut md = Report::new(
        "CreateTransaction: full 512-byte buffer",
        "The buffer is filled to its 512-byte capacity; buffer_size must read \
         512 and every payload byte must round-trip.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);

    md.step("Action: payer creates a transaction holding 512 bytes of 0xFF");
    let transaction = create_transaction(&mut svm, &world.payer, 2, 20, &[0xFF; 512]);

    md.step("After: the full buffer round-trips");
    let data = svm
        .get_account(&transaction)
        .expect("transaction account exists")
        .data;
    let buf_size = u16::from_le_bytes(data[8..10].try_into().unwrap());
    md.check("buffer_size", 512u16, buf_size);
    md.check("all 512 payload bytes are 0xFF", true, data[10..522].iter().all(|&b| b == 0xFF));
}

#[test]
fn test_create_transaction_empty_buffer() {
    let mut md = Report::new(
        "CreateTransaction: empty buffer",
        "A zero-length payload is legal: the account is still created at its \
         full 512-byte capacity, with buffer_size 0 and the buffer all zeroes.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);

    md.step("Action: payer creates a transaction with an empty payload");
    let transaction = create_transaction(&mut svm, &world.payer, 3, 30, &[]);

    md.step("After: the account exists with a zero logical size");
    let data = svm
        .get_account(&transaction)
        .expect("transaction account exists")
        .data;
    let buf_size = u16::from_le_bytes(data[8..10].try_into().unwrap());
    md.check("buffer_size", 0u16, buf_size);
    md.check("buffer is all zeroes", true, data[10..522].iter().all(|&b| b == 0));
}

#[test]
fn test_create_transaction_account_already_initialized() {
    let mut md = Report::new(
        "CreateTransaction: double create is rejected",
        "The transaction PDA is created exactly once; the identical create \
         replayed against the existing account must fail.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);

    md.step("Setup: the first create succeeds (50 bytes of 0xAB)");
    let transaction = create_transaction(&mut svm, &world.payer, 4, 40, &[0xAB; 50]);

    md.step("Action: the identical create against the existing account → must fail");
    let mut tx_buffer = [0u8; 512];
    tx_buffer[..50].copy_from_slice(&[0xAB; 50]);
    let args = CreateTransactionIxData {
        transaction_index: 4,
        primary_seed: 40,
        tx_buffer,
        buffer_size: 50,
    };
    let ix = create_transaction_ix(&world.payer, transaction, &args);
    let rejection = send_err(&mut svm, ix, &[&world.payer]);
    md.block(
        "rejection",
        MarkdownBlock::Fenced { lang: "console".into(), body: rejection },
    );

    md.step("After: the original buffer is intact");
    let data = svm
        .get_account(&transaction)
        .expect("transaction account exists")
        .data;
    md.check("buffer_size", 50u16, u16::from_le_bytes(data[8..10].try_into().unwrap()));
    md.check("payload bytes are 0xAB", true, data[10..60].iter().all(|&b| b == 0xAB));
}
