## ExecuteTransaction: set the spending limit — PASS

> An UpdateMultisig transaction with update_type 2 buffers a spending limit of 1 SOL; executing it must write the limit into the config.

### Setup: multisig of two admins, threshold 0 (no votes needed to execute)

### Action: buffer update_type 2 (spending limit 1 SOL) and execute

### After: the config records the new limit

- [x] spending_limit: `1000000000`
