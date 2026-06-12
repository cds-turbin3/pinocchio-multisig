## CreateProposal: wrong proposal PDA is rejected — PASS

> The passed account is a PDA derived without the primary seed, while the data says seed 0; the program's own derivation cannot match this address, so the create must fail.

### Setup: initialize the multisig

### Action: create against a PDA derived without the seed → must fail

**rejection**

```console
InstructionError(0, InvalidAccountOwner)
```

### After: nothing was created at the mismatched address

- [x] account exists at wrong PDA: `false`
