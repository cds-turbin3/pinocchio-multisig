## CreateProposal: uninitialized multisig is rejected — PASS

> The multisig PDA is derived but never initialized, so there is no account behind it; a proposal against thin air must fail.

### Action: create a proposal without ever calling init_multisig → must fail

**rejection**

```console
InstructionError(0, InvalidAccountData)
```

### After: no proposal account was created

- [x] proposal account exists: `false`
