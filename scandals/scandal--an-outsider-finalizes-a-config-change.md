## Scandal: an outsider finalizes a config change — PASS

> ExecuteTransaction authorizes the executor with `payer.is_signer()` and nothing more. An account that is not a member or admin can finalize a proposal, here raising the multisig's spending limit.

How to read this: a scandal report PASSES when the defect reproduces, so the green status and every row below confirm a contract violation, not correct behavior.

### Setup: a two-admin multisig (threshold 0); Outsider is not in the member set

### Admin:1 opens an UpdateMultisig proposal to set the spending limit to 1 SOL

### Action: Outsider (a non-member) executes the proposal, signing only for themselves

In the authority flowchart below, the single signer arrow into the program comes from Outsider, who appears nowhere in the member roster. That one signature is the whole of the authorization.

**Authority flow (signers in green, the program in blue, accounts it wrote in yellow)**

```mermaid
flowchart LR
    classDef signer fill:#d4edda,stroke:#28a745;
    classDef program fill:#cce5ff,stroke:#007bff;
    classDef writable fill:#fff3cd,stroke:#ffc107;
    pinocchio_multisig[pinocchio_multisig]:::program
    Outsider([Outsider]):::signer
    Multisig[(Multisig)]:::writable
    Proposal_1[("Proposal:1")]:::writable
    Transaction_10[("Transaction:10")]:::writable
    Outsider -->|signs| pinocchio_multisig
    pinocchio_multisig -->|writes| Multisig
    pinocchio_multisig -->|writes| Proposal_1
    pinocchio_multisig -->|writes| Transaction_10
```

### After: the config changed at the hand of someone with no membership

**Before and after Outsider executed the proposal**

| Observation | Before execute | After execute | What it means |
|---|---|---|---|
| spending_limit (lamports) | 0 | 1000000000 | raised to 1 SOL by a non-member; Execute checks only payer.is_signer() |
| multisig transaction_index | 0 | 1 | the config change is recorded as executed |
| was the executor ever a member? | Outsider: no | Outsider: still no | no membership was required to finalize the change |
