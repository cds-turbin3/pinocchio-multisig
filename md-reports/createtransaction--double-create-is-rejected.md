## CreateTransaction: double create is rejected — PASS

> The transaction PDA is created exactly once; the identical create replayed against the existing account must fail.

### Setup: the first create succeeds (50 bytes of 0xAB)

### Action: the identical create against the existing account → must fail

**rejection**

```console
InstructionError(0, AccountAlreadyInitialized)
```

### After: the original buffer is intact

- [x] buffer_size: `50`
- [x] payload bytes are 0xAB: `true`
