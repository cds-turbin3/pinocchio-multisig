//! InitMultisig: the happy paths (no members, mixed roles, all admins) and
//! the two rejections (more admins than members, double init).

use litesvm_utils::{MarkdownBlock, Report, Signer, TestSVM};

mod common;
use common::*;

#[test]
fn test_init_multisig_no_members() {
    let mut md = Report::new(
        "InitMultisig: empty multisig",
        "Initializing with zero members creates the config and treasury PDAs \
         and records the thresholds; the member roster stays empty.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 0);

    md.step("Action: payer initializes the multisig with min_threshold 2 and no members");
    init_multisig(&mut svm, &world, 2, &[], &[]);

    md.step("After: the header records the config; counters are zero");
    let state = multisig_state(&svm, &world);
    md.check("num_members", 0u8, state.num_members);
    md.check("admin_counter", 0u8, state.admin_counter);
    md.check("min_threshold", 2u8, state.min_threshold);
    md.check("max_expiry", MAX_EXPIRY, state.max_expiry);
}

#[test]
fn test_init_multisig_with_members() {
    let mut md = Report::new(
        "InitMultisig: two admins and one normal member",
        "Member accounts trail the instruction's fixed accounts, admins first. \
         The roster must come back in that order: admin slots at the low \
         indices, normal members appended after.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 1);
    let admin_1 = svm.actor("Admin:1", FUND);
    let admin_2 = svm.actor("Admin:2", FUND);
    let member_1 = svm.actor("Member:1", FUND);

    md.step("Action: initialize with admins [Admin:1, Admin:2] and member [Member:1]");
    init_multisig(
        &mut svm,
        &world,
        2,
        &[admin_1.pubkey(), admin_2.pubkey()],
        &[member_1.pubkey()],
    );

    md.step("After: counters match and the roster preserves admin-first ordering");
    let state = multisig_state(&svm, &world);
    md.check("num_members", 3u8, state.num_members);
    md.check("admin_counter", 2u8, state.admin_counter);
    md.check("min_threshold", 2u8, state.min_threshold);
    md.check("max_expiry", MAX_EXPIRY, state.max_expiry);

    md.check("roster[0] is Admin:1", admin_1.pubkey().to_bytes(), member_at(&svm, &world, 0).pubkey);
    md.check("roster[1] is Admin:2", admin_2.pubkey().to_bytes(), member_at(&svm, &world, 1).pubkey);
    md.check("roster[2] is Member:1", member_1.pubkey().to_bytes(), member_at(&svm, &world, 2).pubkey);
}

#[test]
fn test_init_multisig_all_admins() {
    let mut md = Report::new(
        "InitMultisig: every member is an admin",
        "A roster of two admins and no normal members: the member counter and \
         the admin counter must agree.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 2);
    let admin_1 = svm.actor("Admin:1", FUND);
    let admin_2 = svm.actor("Admin:2", FUND);

    md.step("Action: initialize with admins [Admin:1, Admin:2] and no normal members");
    init_multisig(&mut svm, &world, 2, &[admin_1.pubkey(), admin_2.pubkey()], &[]);

    md.step("After: both counters read 2");
    let state = multisig_state(&svm, &world);
    md.check("num_members", 2u8, state.num_members);
    md.check("admin_counter", 2u8, state.admin_counter);
    md.check("min_threshold", 2u8, state.min_threshold);
    md.check("max_expiry", MAX_EXPIRY, state.max_expiry);
}

#[test]
fn test_init_multisig_invalid_data() {
    let mut md = Report::new(
        "InitMultisig: more admins than members is rejected",
        "num_admins and num_members travel together in the data; a config \
         claiming 2 admins out of 1 member is internally inconsistent and the \
         program must refuse to create anything from it.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 4);

    md.step("Action: init claiming num_members 1 but num_admins 2 → must fail");
    let ix = init_multisig_ix(&world, 2, 1, 2, &[]);
    let rejection = send_err(&mut svm, ix, &[&world.payer]);
    md.block(
        "rejection",
        MarkdownBlock::Fenced { lang: "console".into(), body: rejection },
    );

    md.step("After: no multisig account was created");
    md.check("multisig account exists", false, svm.get_account(&world.multisig).is_some());
}

#[test]
fn test_init_multisig_account_already_initialized() {
    let mut md = Report::new(
        "InitMultisig: double init is rejected",
        "The multisig PDA is created exactly once; replaying the identical \
         init against the now-existing account must fail and leave the \
         original config untouched.",
    );

    let mut svm = backend();
    let world = multisig_world(&mut svm, 5);

    md.step("Setup: the first init succeeds (min_threshold 1, no members)");
    let ix = init_multisig_ix(&world, 1, 0, 0, &[]);
    send_ok(&mut svm, ix.clone(), &[&world.payer]);

    md.step("Action: the identical init against the same PDA → must fail");
    let rejection = send_err(&mut svm, ix, &[&world.payer]);
    md.block(
        "rejection",
        MarkdownBlock::Fenced { lang: "console".into(), body: rejection },
    );

    md.step("After: the original config is intact");
    md.check("min_threshold", 1u8, multisig_state(&svm, &world).min_threshold);
}
