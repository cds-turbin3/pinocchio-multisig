# Test suite runs on anchor-litesvm's litesvm backend; see
# ANCHOR_LITESVM_MIGRATION.md for the dependency shape and suite layout.

default: test

# Build the SBF program the tests deploy (target/deploy/pinocchio_multisig.so)
build-sbf:
    cargo build-sbf

# Run all tests. The `testing` feature activates the optional
# litesvm-pinocchio dependency (host-only Discriminator derive).
test: build-sbf
    cargo test --features testing

# Run one test file, e.g. `just test-one vote_tests`
test-one name: build-sbf
    cargo test --features testing --test {{name}}

# Run tests matching a filter within all test files, e.g. `just test-match quorum`
test-match filter: build-sbf
    cargo test --features testing {{filter}}
