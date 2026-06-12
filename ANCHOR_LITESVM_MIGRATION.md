# Testing with anchor-litesvm

The test suite runs on [anchor-litesvm](https://github.com/cds-rs/anchor-litesvm)'s
framework-agnostic layer: `litesvm-utils` provides the `LiteSvmBackend` engine
adapter and the `TestSVM` trait the tests are written against. This is the
trait-level shape the framework prescribes for Pinocchio programs (the
higher-level `AnchorContext` sugar is Anchor-only).

## Running

```bash
cargo test --features testing
```

The `testing` feature matters: it activates the optional `litesvm-pinocchio`
dependency, whose `Discriminator` derive on `MultisigInstructions` generates
the host-only `instruction_names()` table (and the `discriminators` consts the
test builders use). Without the feature the program builds exactly as before;
`cargo tree -e normal` shows zero test crates in the release graph.

The tests execute the prebuilt program at `target/deploy/pinocchio_multisig.so`.
If you change program code, rebuild it first (`cargo build-sbf`).

## Dependency shape (Cargo.toml)

```toml
[dependencies.litesvm-pinocchio]      # macros only, no_std-safe
git = "https://github.com/cds-rs/anchor-litesvm"
branch = "turbin3"
optional = true

[features]
testing = ["dep:litesvm-pinocchio"]

[dev-dependencies]
litesvm-utils = { git = "https://github.com/cds-rs/anchor-litesvm", branch = "turbin3" }
bytemuck = { version = "1.23", features = ["derive"] }
solana-instruction = "3.2"            # thin types for hand-building instructions
solana-sysvar = "3"
solana-system-interface = "3.1"
```

N.B. the pinocchio git dependencies are pinned to rev `3fecb3e` (0.8.4).
Pinocchio's `main` has since moved to the `Address`/`AccountView` API and no
longer compiles this program; do not float the pin without porting the program.

## Suite layout

- `tests/common/world.rs`: the world. `backend()` builds a `LiteSvmBackend`
  with the program deployed and its instruction names registered;
  `multisig_world(svm, seed)` derives and aliases the config/treasury PDAs and
  casts a funded payer. Below that sit one instruction builder and one
  scenario verb per instruction (`init_multisig`, `create_proposal`, `vote`,
  `create_transaction`, `execute_transaction`), plus typed state readers
  (`multisig_state`, `member_at`, `proposal_state`, `proposal_voters`).
- `tests/*_test.rs`: the scenarios. Happy paths thread a `Report` (steps and
  `md.check` assertions; the Markdown lands in `target/md-reports/` on drop);
  negative tests use the plain shape with `send_err`.

Key conventions, from the framework's style guide:

1. Every account is named before the first send. Actors come from
   `svm.actor("Admin:1", FUND)` (deterministic keypair, funded, aliased);
   PDAs get `svm.register_alias`. Failure output then reads "Admin:1",
   not base58.
2. `send` never panics on a program failure; it returns
   `model::Transaction` with `error: Some(..)`. The `send_ok`/`send_err`
   wrappers in the world turn that into the assertion each test means,
   with the rendered CPI tree in the panic message.
3. Each helper-mediated send refreshes the blockhash, so resending an
   identical instruction (the vote-flip tests) needs no
   `expire_blockhash`/warp workarounds.

## Serialization caveat (program quirk, preserved by the tests)

The program is split-brained about `ProposalState`: `Vote` reads and writes a
packed wire format (`from_bytes`/`to_bytes`), while `ExecuteTransaction` reads
the in-memory `repr(C)` layout via pointer cast. The test readers use the
packed form (matching what the vote handler writes), and the exec scenarios
run with `min_threshold: 0` so execution never reads vote-touched state.
That mirrors the original suite's behavior; reconciling the two layouts is a
program fix, not a test fix.

More generally, maintaining multiple representations of the same fact is an
invitation to scandal. So long as they remain synchronized, everything appears
orderly. Once they drift, different actors begin reporting different truths, and
the resulting confusion is often mistaken for a logic error elsewhere. That said,
of the four scandals cataloged in `scandals/`, exactly one is representation
drift of this kind: the `ProposalState` split above, where `Vote` and
`ExecuteTransaction` consult different layouts of the same bytes. The other three
are ordinary missing-check bugs (a zero threshold, an unguarded executor, an
unchecked counter), though the counter underflow interlocks with the split: it
stays hidden today only because execution reads a byte the vote handler never
writes.




