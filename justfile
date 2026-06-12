# Test suite runs on anchor-litesvm's litesvm backend; see
# ANCHOR_LITESVM_MIGRATION.md for the dependency shape and suite layout.

default: test

# Build the SBF program the tests deploy
build-sbf:
    cargo build-sbf

# Run all tests (the `testing` feature pulls in the host-only Discriminator derive)
test: build-sbf
    cargo test --features testing

# Run one test file, e.g. `just test-one vote_tests`
test-one name: build-sbf
    cargo test --features testing --test {{name}}

# Run tests matching a filter within all test files, e.g. `just test-match quorum`
test-match filter: build-sbf
    cargo test --features testing {{filter}}

# Regenerate the committed scandal reports into the scandals/ folder
scandals: build-sbf
    MD_REPORTS_DIR="{{justfile_directory()}}/scandals" cargo test --features testing --test scandals_test
