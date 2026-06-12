## Scandal: a single vote makes the proposal unexecutable — PASS

> Vote writes the proposal in a packed layout; CreateProposal and ExecuteTransaction read it as repr(C). The two layouts place every field past proposal_id at different offsets, so one vote zeroes the bump Execute validates (repr(C) byte 26) and the proposal can never execute again.

How to read this: a scandal report PASSES when the defect reproduces, so the green status and every row below confirm a contract violation, not correct behavior.

### Setup: a two-admin multisig that requires a single yes vote (threshold 1)

### Action: Admin:1 votes yes, then we read the same account back two ways

**Before and after Admin:1's single yes vote**

| Observation | Before the vote | After the vote | What it means |
|---|---|---|---|
| voter roster | 0 voters | Admin:1 | the vote was accepted and recorded |
| yes_votes at packed byte 21 (where Vote writes) | 0 | 1 | the tally Vote maintains sees the vote |
| yes_votes at repr(C) byte 27 (where Execute reads) | 0 | 0 | Execute reads a byte Vote never writes, so the vote is invisible to the quorum gate |
| PDA bump at repr(C) byte 26 (what Execute validates) | 255 | 0 | Vote's packed write zeroed it, so Execute's PDA check now fails |

### Consequence: execution fails PDA validation on the zeroed bump

**execution rejected (bump read as 0, so the derived PDA no longer matches)**

```console
InstructionError(0, InvalidAccountOwner)
```

A freshly created proposal is executable; the first vote bricks it for good, because the tally and the bump both move out from under Execute.
