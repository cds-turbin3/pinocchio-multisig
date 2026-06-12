## InitMultisig: empty multisig — PASS

> Initializing with zero members creates the config and treasury PDAs and records the thresholds; the member roster stays empty.

### Action: payer initializes the multisig with min_threshold 2 and no members

### After: the header records the config; counters are zero

- [x] num_members: `0`
- [x] admin_counter: `0`
- [x] min_threshold: `2`
- [x] max_expiry: `1000000`
