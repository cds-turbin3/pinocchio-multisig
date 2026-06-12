## CreateTransaction: empty buffer — PASS

> A zero-length payload is legal: the account is still created at its full 512-byte capacity, with buffer_size 0 and the buffer all zeroes.

### Action: payer creates a transaction with an empty payload

### After: the account exists with a zero logical size

- [x] buffer_size: `0`
- [x] buffer is all zeroes: `true`
