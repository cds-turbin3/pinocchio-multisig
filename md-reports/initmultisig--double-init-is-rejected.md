## InitMultisig: double init is rejected — PASS

> The multisig PDA is created exactly once; replaying the identical init against the now-existing account must fail and leave the original config untouched.

### Setup: the first init succeeds (min_threshold 1, no members)

### Action: the identical init against the same PDA → must fail

**rejection**

```console
InstructionError(0, AccountAlreadyInitialized)
```

### After: the original config is intact

- [x] min_threshold: `1`
