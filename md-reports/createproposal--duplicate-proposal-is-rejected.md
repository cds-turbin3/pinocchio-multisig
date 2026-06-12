## CreateProposal: duplicate proposal is rejected — PASS

> A proposal PDA is created exactly once; the identical create replayed against the now-existing account must fail.

### Setup: initialize the multisig and create Proposal:1

### Action: the identical create against the existing account → must fail

**rejection**

```console
InstructionError(0, AccountAlreadyInitialized)
```

### After: the original proposal is intact

- [x] proposal_id: `1`
