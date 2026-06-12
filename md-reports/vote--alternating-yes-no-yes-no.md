## Vote: alternating yes/no/yes/no — PASS

> Admin:1 alternates four times; each flip must move exactly one counter, and the roster must end with the voter recorded exactly once. Each helper send gets a fresh blockhash, so the identical resends need no special handling.

### Action: Admin:1 votes yes, no, yes, no, checking the counters after each

- [x] (yes, no) after vote 1: `(1, 0)`
- [x] (yes, no) after vote 2: `(0, 1)`
- [x] (yes, no) after vote 3: `(1, 0)`
- [x] (yes, no) after vote 4: `(0, 1)`

### After: the roster holds the voter exactly once

- [x] roster length: `1`
- [x] roster[0] is Admin:1: `[42, 202, 64, 62, 161, 80, 154, 20, 28, 186, 63, 240, 125, 43, 216, 90, 18, 146, 24, 56, 222, 243, 218, 248, 11, 129, 44, 123, 208, 63, 204, 171]`
