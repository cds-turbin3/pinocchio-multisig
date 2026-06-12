## Scandal: voting no twice fabricates 255 yes votes — PASS

> Vote adjusts its u8 counters with unchecked arithmetic. A member who votes no, then no again, triggers `yes_votes -= 1` at zero; with SBF overflow checks off this wraps to 255, corrupting the tally.

How to read this: a scandal report PASSES when the defect reproduces, so the green status and every row below confirm a contract violation, not correct behavior.

### Setup: a two-admin multisig with one live proposal

### Action: Admin:1 votes no

### Action: Admin:1 votes no again (a redundant re-vote, not a change of mind)

### After: the redundant vote corrupted the tally

**Before and after Admin:1's redundant second 'no' vote**

| Observation | Before (after 1st no) | After (after 2nd no) | What it means |
|---|---|---|---|
| yes_votes | 0 | 255 | `yes_votes -= 1` ran at 0 and wrapped to 255 (SBF overflow checks off) |
| no_votes | 1 | 2 | the redundant vote was counted a second time |
| voter roster size | 1 | 1 | still one voter; the 255 is fabricated, not real |

Paired with a threshold this corrupted value trivially clears, this is a one-account path to a passing proposal (modulo Scandal 1, which keeps execution reading a different byte).
