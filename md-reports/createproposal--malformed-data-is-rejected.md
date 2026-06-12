## CreateProposal: malformed data is rejected — PASS

> The instruction carries the bare discriminator with the args missing entirely; the handler's data parse must fail before any account is touched.

### Setup: initialize the multisig

### Action: send the discriminator with no args → must fail

**rejection**

```console
InstructionError(0, InvalidInstructionData)
```

### After: no proposal account was created

- [x] proposal account exists: `false`
