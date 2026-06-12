## InitMultisig: two admins and one normal member — PASS

> Member accounts trail the instruction's fixed accounts, admins first. The roster must come back in that order: admin slots at the low indices, normal members appended after.

### Action: initialize with admins [Admin:1, Admin:2] and member [Member:1]

### After: counters match and the roster preserves admin-first ordering

- [x] num_members: `3`
- [x] admin_counter: `2`
- [x] min_threshold: `2`
- [x] max_expiry: `1000000`
- [x] roster[0] is Admin:1: `[42, 202, 64, 62, 161, 80, 154, 20, 28, 186, 63, 240, 125, 43, 216, 90, 18, 146, 24, 56, 222, 243, 218, 248, 11, 129, 44, 123, 208, 63, 204, 171]`
- [x] roster[1] is Admin:2: `[28, 242, 73, 158, 42, 11, 21, 230, 49, 113, 11, 151, 42, 76, 176, 220, 108, 23, 253, 158, 224, 176, 116, 148, 76, 67, 186, 116, 195, 61, 100, 194]`
- [x] roster[2] is Member:1: `[237, 208, 228, 133, 107, 79, 119, 122, 164, 32, 172, 82, 20, 140, 168, 146, 109, 188, 0, 127, 58, 246, 10, 100, 244, 82, 216, 92, 96, 43, 183, 143]`
