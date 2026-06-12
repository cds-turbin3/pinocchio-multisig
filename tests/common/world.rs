//! World setup and scenario verbs for the multisig suites.
//!
//! One backend builder, one world struct, and one suite-owned verb per
//! instruction. Every account a test touches is created deterministically
//! (via `svm.actor`) and aliased before the first send, so rendered traces
//! and failure output speak in names ("Payer", "Multisig", "Proposal:1")
//! instead of base58.
//!
//! A note on serialization, because the program is split-brained about it:
//! `InitMultisig` / `CreateProposal` / `CreateTransaction` load their args by
//! pointer cast (`load_ix_data`), so the builders here serialize with the
//! program's own `to_bytes` (same memory layout, same padding). `Vote` parses
//! its three bytes by hand (`VoteIxData::from_bytes`), and `ProposalState`
//! likewise has a packed wire format (`from_bytes`/`to_bytes`) distinct from
//! its in-memory layout; the readers below use whichever form the handler
//! that wrote the data used.

#![allow(dead_code)]

use litesvm_utils::{model, Keypair, LiteSVM, LiteSvmBackend, Pubkey, Signer, TestSVM};
use pinocchio_multisig::{
    helper::account_init::StateDefinition,
    helper::utils::to_bytes,
    instructions::{
        discriminators, CreateTransactionIxData, InitMultisigIxData, MultisigInstructions,
        UpdateMemberIxData, UpdateMultisigIxData,
    },
    state::{MemberState, MultisigState, ProposalState},
};
use solana_instruction::{AccountMeta, Instruction};
use solana_system_interface::program as system_program;
use solana_sysvar::{clock, rent};

pub const PROGRAM_SO: &str = "target/deploy/pinocchio_multisig.so";
pub const FUND: u64 = 10_000_000_000;
pub const MAX_EXPIRY: u64 = 1_000_000;
/// Feb 09 2089: an expiry no test will ever reach, for proposals that must stay live.
pub const FAR_EXPIRY: u64 = 3_758_794_966;

pub fn program_id() -> Pubkey {
    Pubkey::from(pinocchio_multisig::ID)
}

/// A fresh backend with the program deployed and its instruction names
/// registered, so frames render `pinocchio_multisig::Vote` instead of the
/// bare program alias.
pub fn backend() -> LiteSvmBackend {
    let mut svm = LiteSvmBackend::new(LiteSVM::new());
    svm.deploy_from_file(&program_id(), PROGRAM_SO, "pinocchio_multisig");
    svm.register_program_instructions(&program_id(), MultisigInstructions::instruction_names());
    svm
}

/// The multisig cast for one primary seed: a funded payer plus the config and
/// treasury PDAs (derived now, on chain only after `init_multisig`).
pub struct MultisigWorld {
    pub payer: Keypair,
    pub primary_seed: u16,
    pub multisig: Pubkey,
    pub multisig_bump: u8,
    pub treasury: Pubkey,
}

pub fn multisig_world(svm: &mut LiteSvmBackend, primary_seed: u16) -> MultisigWorld {
    let payer = svm.actor("Payer", FUND);
    let (multisig, multisig_bump) =
        Pubkey::find_program_address(&[b"multisig", &primary_seed.to_le_bytes()], &program_id());
    let (treasury, _) =
        Pubkey::find_program_address(&[b"treasury", multisig.as_ref()], &program_id());
    svm.register_alias(&multisig, "Multisig");
    svm.register_alias(&treasury, "Treasury");
    MultisigWorld { payer, primary_seed, multisig, multisig_bump, treasury }
}

// --- send helpers -----------------------------------------------------------
//
// `TestSVM::send` never panics on a program failure; it returns the model with
// `error: Some(..)`. These two wrappers turn that into the assertion each test
// means, with the rendered CPI tree in the panic message.

pub fn send_ok(
    svm: &mut LiteSvmBackend,
    ix: Instruction,
    signers: &[&Keypair],
) -> model::Transaction {
    let tx = svm.send(&[ix], signers);
    if let Some(err) = &tx.error {
        panic!(
            "expected success, got: {err}\n{}\nlogs:\n{}",
            tx.pretty_cpi_tree(),
            tx.logs.join("\n")
        );
    }
    tx
}

pub fn send_err(svm: &mut LiteSvmBackend, ix: Instruction, signers: &[&Keypair]) -> String {
    let tx = svm.send(&[ix], signers);
    match tx.error {
        Some(err) => err,
        None => panic!("expected failure, but it succeeded\n{}", tx.pretty_cpi_tree()),
    }
}

// --- PDA derivations --------------------------------------------------------

pub fn proposal_pda(multisig: &Pubkey, proposal_seed: u16) -> (Pubkey, u8) {
    Pubkey::find_program_address(
        &[b"proposal", multisig.as_ref(), &proposal_seed.to_le_bytes()],
        &program_id(),
    )
}

pub fn transaction_pda(transaction_seed: u16) -> (Pubkey, u8) {
    Pubkey::find_program_address(
        &[b"transaction", &transaction_seed.to_le_bytes()],
        &program_id(),
    )
}

// --- instruction builders ---------------------------------------------------

/// InitMultisig. `member_keys` is admins first, then normal members; the
/// counts travel in the data, the keys as trailing accounts.
pub fn init_multisig_ix(
    world: &MultisigWorld,
    min_threshold: u8,
    num_members: u8,
    num_admins: u8,
    member_keys: &[Pubkey],
) -> Instruction {
    let args = InitMultisigIxData {
        max_expiry: MAX_EXPIRY,
        primary_seed: world.primary_seed,
        min_threshold,
        num_members,
        num_admins,
    };
    let mut data = vec![discriminators::InitMultisig];
    data.extend_from_slice(unsafe { to_bytes(&args) });

    let mut accounts = vec![
        AccountMeta::new(world.payer.pubkey(), true),
        AccountMeta::new(world.multisig, false),
        AccountMeta::new(world.treasury, false),
        AccountMeta::new_readonly(rent::ID, false),
        AccountMeta::new_readonly(system_program::ID, false),
    ];
    accounts.extend(member_keys.iter().map(|k| AccountMeta::new(*k, false)));

    Instruction { program_id: program_id(), accounts, data }
}

/// CreateProposal against explicit proposal and multisig addresses (so
/// negative tests can pass a wrong PDA or a non-multisig account) and a raw
/// `tx_type` byte (so they can pass an invalid one). The hand-packed layout
/// (expiry, seed, type, 5 pad bytes) is byte-identical to
/// `to_bytes(&CreateProposalIxData)`.
pub fn create_proposal_ix(
    creator: &Keypair,
    proposal: Pubkey,
    multisig: Pubkey,
    expiry: u64,
    proposal_seed: u16,
    tx_type: u8,
) -> Instruction {
    let data = [
        vec![discriminators::CreateProposal],
        expiry.to_le_bytes().to_vec(),
        proposal_seed.to_le_bytes().to_vec(),
        vec![tx_type],
        vec![0; 5],
    ]
    .concat();
    create_proposal_ix_with_data(creator, proposal, multisig, data)
}

/// The accounts of CreateProposal with caller-supplied data, for the
/// malformed-data rejections.
pub fn create_proposal_ix_with_data(
    creator: &Keypair,
    proposal: Pubkey,
    multisig: Pubkey,
    data: Vec<u8>,
) -> Instruction {
    Instruction {
        program_id: program_id(),
        accounts: vec![
            AccountMeta::new(creator.pubkey(), true),
            AccountMeta::new(proposal, false),
            AccountMeta::new_readonly(multisig, false),
            AccountMeta::new_readonly(rent::ID, false),
            AccountMeta::new_readonly(clock::ID, false),
            AccountMeta::new_readonly(system_program::ID, false),
        ],
        data,
    }
}

/// Vote: three bytes, parsed by the program's own `VoteIxData::from_bytes`
/// (multisig bump, proposal bump, vote). The bumps are validated on chain
/// against the derived addresses, so they must be the real ones.
pub fn vote_ix(
    world: &MultisigWorld,
    voter: &Keypair,
    proposal: Pubkey,
    proposal_bump: u8,
    vote: u8,
) -> Instruction {
    let data = vec![
        discriminators::Vote,
        world.multisig_bump,
        proposal_bump,
        vote,
    ];
    Instruction {
        program_id: program_id(),
        accounts: vec![
            AccountMeta::new(voter.pubkey(), true),
            AccountMeta::new(world.multisig, false),
            AccountMeta::new(proposal, false),
            AccountMeta::new_readonly(rent::ID, false),
            AccountMeta::new_readonly(system_program::ID, false),
        ],
        data,
    }
}

pub fn create_transaction_ix(
    payer: &Keypair,
    transaction: Pubkey,
    args: &CreateTransactionIxData,
) -> Instruction {
    let mut data = vec![discriminators::CreateTransaction];
    data.extend_from_slice(unsafe { to_bytes(args) });
    Instruction {
        program_id: program_id(),
        accounts: vec![
            AccountMeta::new(payer.pubkey(), true),
            AccountMeta::new(transaction, false),
            AccountMeta::new_readonly(rent::ID, false),
            AccountMeta::new_readonly(system_program::ID, false),
        ],
        data,
    }
}

/// ExecuteTransaction. `extras` carries whatever accounts the buffered
/// instruction's CPI needs (e.g. transfer source and destination); the four
/// multisig accounts plus rent and the system program are always first.
pub fn execute_transaction_ix(
    world: &MultisigWorld,
    proposal: Pubkey,
    transaction: Pubkey,
    extras: &[AccountMeta],
) -> Instruction {
    execute_transaction_ix_as(&world.payer.pubkey(), world, proposal, transaction, extras)
}

/// ExecuteTransaction with an explicit executor in account slot 0, so a test
/// can have someone other than the world's payer pull the trigger. The program
/// only checks that this account signed, never that it is a member or admin.
pub fn execute_transaction_ix_as(
    executor: &Pubkey,
    world: &MultisigWorld,
    proposal: Pubkey,
    transaction: Pubkey,
    extras: &[AccountMeta],
) -> Instruction {
    let mut accounts = vec![
        AccountMeta::new(*executor, true),
        AccountMeta::new(world.multisig, false),
        AccountMeta::new(proposal, false),
        AccountMeta::new(transaction, false),
        AccountMeta::new_readonly(rent::ID, false),
        AccountMeta::new_readonly(system_program::ID, false),
    ];
    accounts.extend_from_slice(extras);
    Instruction {
        program_id: program_id(),
        accounts,
        data: vec![discriminators::ExecuteTransaction],
    }
}

// --- scenario verbs ---------------------------------------------------------

/// Initialize the multisig with `admins` first, `members` after, deriving the
/// counts from the slices. Panics (with logs) if the program rejects it.
pub fn init_multisig(
    svm: &mut LiteSvmBackend,
    world: &MultisigWorld,
    min_threshold: u8,
    admins: &[Pubkey],
    members: &[Pubkey],
) {
    let keys: Vec<Pubkey> = admins.iter().chain(members.iter()).copied().collect();
    let ix = init_multisig_ix(
        world,
        min_threshold,
        keys.len() as u8,
        admins.len() as u8,
        &keys,
    );
    send_ok(svm, ix, &[&world.payer]);
}

/// Create a proposal (aliased "Proposal:<seed>") and return its address and bump.
pub fn create_proposal(
    svm: &mut LiteSvmBackend,
    world: &MultisigWorld,
    creator: &Keypair,
    proposal_seed: u16,
    tx_type: u8,
) -> (Pubkey, u8) {
    let (proposal, bump) = proposal_pda(&world.multisig, proposal_seed);
    svm.register_alias(&proposal, &format!("Proposal:{proposal_seed}"));
    let ix = create_proposal_ix(
        creator,
        proposal,
        world.multisig,
        FAR_EXPIRY,
        proposal_seed,
        tx_type,
    );
    send_ok(svm, ix, &[creator]);
    (proposal, bump)
}

pub fn vote(
    svm: &mut LiteSvmBackend,
    world: &MultisigWorld,
    voter: &Keypair,
    proposal: Pubkey,
    proposal_bump: u8,
    choice: u8,
) {
    let ix = vote_ix(world, voter, proposal, proposal_bump, choice);
    send_ok(svm, ix, &[voter]);
}

/// Create a transaction account (aliased "Transaction:<seed>") holding
/// `buffer` (at most 512 bytes), and return its address.
pub fn create_transaction(
    svm: &mut LiteSvmBackend,
    payer: &Keypair,
    transaction_index: u64,
    transaction_seed: u16,
    buffer: &[u8],
) -> Pubkey {
    let mut tx_buffer = [0u8; 512];
    tx_buffer[..buffer.len()].copy_from_slice(buffer);
    let args = CreateTransactionIxData {
        transaction_index,
        primary_seed: transaction_seed,
        tx_buffer,
        buffer_size: buffer.len() as u16,
    };
    let (transaction, _) = transaction_pda(transaction_seed);
    svm.register_alias(&transaction, &format!("Transaction:{transaction_seed}"));
    send_ok(svm, create_transaction_ix(payer, transaction, &args), &[payer]);
    transaction
}

pub fn execute_transaction(
    svm: &mut LiteSvmBackend,
    world: &MultisigWorld,
    proposal: Pubkey,
    transaction: Pubkey,
) {
    let ix = execute_transaction_ix(world, proposal, transaction, &[]);
    send_ok(svm, ix, &[&world.payer]);
}

// --- transaction buffers ----------------------------------------------------
//
// A buffered instruction is `[target program id (32 bytes)] ++ [its data]`.

pub fn update_member_buffer(operation: u8, member: &Pubkey, role: u8) -> Vec<u8> {
    let args = UpdateMemberIxData {
        operation,
        member_data: {
            let mut data = [0u8; 33];
            data[..32].copy_from_slice(member.as_ref());
            data[32] = role;
            data
        },
    };
    let mut buf = program_id().to_bytes().to_vec();
    buf.extend_from_slice(unsafe { to_bytes(&args) });
    buf
}

pub fn update_multisig_buffer(update_type: u8, value: u64, threshold: u8) -> Vec<u8> {
    let args = UpdateMultisigIxData { value, update_type, threshold };
    let mut buf = program_id().to_bytes().to_vec();
    buf.extend_from_slice(unsafe { to_bytes(&args) });
    buf
}

/// A System Program transfer: instruction index 2, then the lamports.
pub fn system_transfer_buffer(lamports: u64) -> Vec<u8> {
    let mut buf = system_program::ID.to_bytes().to_vec();
    buf.extend_from_slice(&2u32.to_le_bytes());
    buf.extend_from_slice(&lamports.to_le_bytes());
    buf
}

// --- state readers ----------------------------------------------------------

/// The multisig header (a Pod struct, read straight off the account bytes).
pub fn multisig_state(svm: &LiteSvmBackend, world: &MultisigWorld) -> MultisigState {
    let account = svm.get_account(&world.multisig).expect("multisig account exists");
    bytemuck::pod_read_unaligned(&account.data[..MultisigState::LEN])
}

/// The member roster entry at `index` (admins occupy the low indices).
pub fn member_at(svm: &LiteSvmBackend, world: &MultisigWorld, index: usize) -> MemberState {
    let account = svm.get_account(&world.multisig).expect("multisig account exists");
    let start = MultisigState::LEN + index * MemberState::LEN;
    bytemuck::pod_read_unaligned(&account.data[start..start + MemberState::LEN])
}

/// The proposal header, via the program's packed wire format (the form the
/// vote handler writes).
pub fn proposal_state(svm: &LiteSvmBackend, proposal: &Pubkey) -> ProposalState {
    let account = svm.get_account(proposal).expect("proposal account exists");
    ProposalState::from_bytes(&account.data).expect("proposal state parses")
}

/// The voter roster: 32-byte pubkeys appended after the proposal header.
pub fn proposal_voters(svm: &LiteSvmBackend, proposal: &Pubkey) -> Vec<[u8; 32]> {
    let account = svm.get_account(proposal).expect("proposal account exists");
    account.data[ProposalState::LEN..]
        .chunks_exact(32)
        .map(|c| c.try_into().unwrap())
        .collect()
}
