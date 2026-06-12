## CreateTransaction: buffer round-trip — PASS

> The transaction account stores a 512-byte instruction buffer plus its logical size; bytes past `buffer_size` stay zeroed.

### Action: payer creates a transaction holding 100 bytes of 0x01

### After: the account data pins the layout contract

- [x] transaction_index: `1`
- [x] buffer_size: `100`
