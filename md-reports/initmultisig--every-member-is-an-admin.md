## InitMultisig: every member is an admin — PASS

> A roster of two admins and no normal members: the member counter and the admin counter must agree.

### Action: initialize with admins [Admin:1, Admin:2] and no normal members

### After: both counters read 2

- [x] num_members: `2`
- [x] admin_counter: `2`
- [x] min_threshold: `2`
- [x] max_expiry: `1000000`
