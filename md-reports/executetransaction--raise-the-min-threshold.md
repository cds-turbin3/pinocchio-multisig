## ExecuteTransaction: raise the min threshold — PASS

> An UpdateMultisig transaction with update_type 1 buffers a new min_threshold; executing it must write 3 into the config.

### Setup: multisig of two admins, threshold 0 (no votes needed to execute)

### Action: buffer update_type 1 (min_threshold 3) and execute

### After: the config records the new threshold

- [x] min_threshold: `3`
