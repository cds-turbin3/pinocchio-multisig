## CreateTransaction: full 512-byte buffer — PASS

> The buffer is filled to its 512-byte capacity; buffer_size must read 512 and every payload byte must round-trip.

### Action: payer creates a transaction holding 512 bytes of 0xFF

### After: the full buffer round-trips

- [x] buffer_size: `512`
- [x] all 512 payload bytes are 0xFF: `true`
