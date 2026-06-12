## Vote: two yes votes, then one flips to no — PASS

> Both admins vote yes, then Admin:1 flips: the counters split 1/1, and the changed voter is re-appended at the roster's end (the roster orders by most recent vote, not first vote).

### Action: both admins vote yes

- [x] yes_votes after both: `2`
- [x] no_votes after both: `0`

### Action: Admin:1 flips to no

### After: counters split, roster reordered

- [x] yes_votes: `1`
- [x] no_votes: `1`
- [x] roster length: `2`
- [x] roster[0] is Admin:2: `[28, 242, 73, 158, 42, 11, 21, 230, 49, 113, 11, 151, 42, 76, 176, 220, 108, 23, 253, 158, 224, 176, 116, 148, 76, 67, 186, 116, 195, 61, 100, 194]`
- [x] roster[1] is Admin:1 (re-appended): `[42, 202, 64, 62, 161, 80, 154, 20, 28, 186, 63, 240, 125, 43, 216, 90, 18, 146, 24, 56, 222, 243, 218, 248, 11, 129, 44, 123, 208, 63, 204, 171]`
