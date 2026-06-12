## CreateProposal: a normal member may not propose — PASS

> The roster has one admin and one normal member; a normal member may vote but not propose, so a create signed by Member:1 must fail.

### Setup: initialize with admin [Admin:1] and member [Member:1]

### Action: Member:1 tries to create a proposal → must fail

**rejection**

```console
InstructionError(0, InvalidAccountData)
```

### After: no proposal account was created

- [x] proposal account exists: `false`
