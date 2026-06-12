## CreateProposal: an admin opens a proposal — PASS

> The proposal PDA is seeded by the multisig and a caller-chosen primary seed. Creation records the id, status Draft, and the tx type.

### Setup: initialize the multisig (payer is implicitly allowed: no members)

### Action: payer creates proposal with primary seed 1, type Cpi

### After: the proposal header round-trips the args

- [x] proposal_id: `1`
- [x] status is Draft: `0`
- [x] tx_type is Cpi: `0`
