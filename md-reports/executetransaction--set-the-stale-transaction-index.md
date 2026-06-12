## ExecuteTransaction: set the stale transaction index — PASS

> An UpdateMultisig transaction with update_type 3 buffers a stale transaction index of 100; executing it must write the index into the config.

### Setup: multisig of two admins, threshold 0 (no votes needed to execute)

### Action: buffer update_type 3 (stale index 100) and execute

### After: the config records the new stale index

- [x] stale_transaction_index: `100`
