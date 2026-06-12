## InitMultisig: more admins than members is rejected — PASS

> num_admins and num_members travel together in the data; a config claiming 2 admins out of 1 member is internally inconsistent and the program must refuse to create anything from it.

### Action: init claiming num_members 1 but num_admins 2 → must fail

**rejection**

```console
InstructionError(0, InvalidAccountData)
```

### After: no multisig account was created

- [x] multisig account exists: `false`
