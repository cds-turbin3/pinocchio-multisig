## CreateProposal: foreign multisig account is rejected — PASS

> A funded system-owned account stands in for the multisig; the program must reject an account it does not own.

### Action: create a proposal against FakeMultisig (system-owned) → must fail

**rejection**

```console
InstructionError(0, InvalidAccountData)
```

### After: no proposal account was created

- [x] proposal account exists: `false`
