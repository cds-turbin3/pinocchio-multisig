## Scandal: a treasury transfer executes with zero approvals — PASS

> init_multisig accepts min_threshold = 0 with no lower bound, and the execution gate is `yes_votes < min_threshold`. With threshold 0 the gate is `0 < 0` (false), so a proposal moves real funds without a single recorded vote.

How to read this: a scandal report PASSES when the defect reproduces, so the green status and every row below confirm a contract violation, not correct behavior.

### Setup: a two-admin multisig configured to require zero votes (threshold 0)

An M-of-N multisig that needs 0 approvals is a contradiction in terms, yet init_multisig validates only `num_members >= num_admins` and lets this through.

### Action: Admin:1 opens a CPI proposal to move 0.05 SOL, and nobody votes

### Execute with no approvals on record

The diagrams below come from the executed transaction itself: the authority flowchart shows every signer and every account the program wrote, and nowhere in it is an approval gate. Source and Payer sign, the program writes the treasury-side accounts, and the funds land in Destination.

**Authority flow (signers in green, the program in blue, accounts it wrote in yellow)**

```mermaid
flowchart LR
    classDef signer fill:#d4edda,stroke:#28a745;
    classDef program fill:#cce5ff,stroke:#007bff;
    classDef writable fill:#fff3cd,stroke:#ffc107;
    pinocchio_multisig[pinocchio_multisig]:::program
    Payer([Payer]):::signer
    Multisig[(Multisig)]:::writable
    Proposal_1[("Proposal:1")]:::writable
    Transaction_10[("Transaction:10")]:::writable
    Source([Source]):::signer
    Destination[(Destination)]:::writable
    System[System]:::program
    Payer -->|signs| pinocchio_multisig
    Source -->|signs| pinocchio_multisig
    Source -->|signs| System
    pinocchio_multisig -->|writes| Multisig
    pinocchio_multisig -->|writes| Proposal_1
    pinocchio_multisig -->|writes| Transaction_10
    pinocchio_multisig -->|writes| Destination
    System -->|writes| Destination
```

**CPI tree (the buffered instruction replayed)**

```mermaid
sequenceDiagram
    autonumber
    participant Payer
    participant pinocchio_multisig
    participant System
    Payer ->>+ pinocchio_multisig: ?
    pinocchio_multisig ->>+ System: Transfer
    System -->>- pinocchio_multisig: ok
    pinocchio_multisig -->>- Payer: ok (2118cu)
```

### After: the money moved, and not one vote was ever cast

**Before and after execution**

| Observation | Before execute | After execute | What it means |
|---|---|---|---|
| recorded yes votes | 0 | 0 | the transfer cleared with zero approvals |
| voter roster size | 0 | 0 | nobody voted, before or after |
| Source balance (lamports) | 1000000000 | 950000000 | debited 0.05 SOL (50000000 lamports) |
| Destination balance (lamports) | 100000000 | 150000000 | credited 0.05 SOL (50000000 lamports) |
| multisig transaction_index | 0 | 1 | the program records the transfer as executed |
