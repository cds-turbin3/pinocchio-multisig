## ExecuteTransaction: System transfer via CPI — PASS

> A Cpi-type transaction buffers a foreign instruction (System transfer of 0.05 SOL); execute replays it with the trailing accounts, and the multisig's transaction index advances.

### Setup: buffer a System transfer of 50_000_000 lamports, Source -> Destination

### Action: execute with the transfer's accounts trailing (Source signs)

### After: exactly 0.05 SOL moved, and the transaction index advanced

- [x] source debited exactly: `50000000`
- [x] destination credited exactly: `50000000`
- [x] transaction_index advanced: `1`
