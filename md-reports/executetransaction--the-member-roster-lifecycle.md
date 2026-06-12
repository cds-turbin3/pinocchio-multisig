## ExecuteTransaction: the member roster lifecycle — PASS

> Add a normal member, remove them, promote a new admin, and remove admins, checking after each step that the roster keeps its invariant: admins occupy the low indices, normal members are appended after, and removing an admin swaps the last admin into the hole before left-shifting the normal members.

### Setup: multisig of two admins, threshold 0 (no votes needed to execute)

### Add Member:1 as a normal member

- [x] num_members after add: `3`
- [x] admin_counter unchanged: `2`
- [x] roster[0] is Admin:1: `[42, 202, 64, 62, 161, 80, 154, 20, 28, 186, 63, 240, 125, 43, 216, 90, 18, 146, 24, 56, 222, 243, 218, 248, 11, 129, 44, 123, 208, 63, 204, 171]`
- [x] roster[1] is Admin:2: `[28, 242, 73, 158, 42, 11, 21, 230, 49, 113, 11, 151, 42, 76, 176, 220, 108, 23, 253, 158, 224, 176, 116, 148, 76, 67, 186, 116, 195, 61, 100, 194]`
- [x] roster[2] is Member:1 (appended): `[237, 208, 228, 133, 107, 79, 119, 122, 164, 32, 172, 82, 20, 140, 168, 146, 109, 188, 0, 127, 58, 246, 10, 100, 244, 82, 216, 92, 96, 43, 183, 143]`

### Remove Member:1 again

- [x] num_members after remove: `2`

### Promote Admin:3 (a new admin slots in after the existing admins)

- [x] num_members after admin add: `3`
- [x] admin_counter after admin add: `3`
- [x] roster[2] is Admin:3: `[11, 186, 88, 231, 12, 140, 101, 83, 124, 89, 225, 252, 84, 204, 171, 95, 179, 181, 77, 55, 63, 190, 63, 158, 241, 250, 218, 73, 11, 10, 77, 239]`

### Add Member:2, so admin removal has a normal member to left-shift

### Remove the first admin (Admin:1): last admin swaps into the hole

- [x] num_members after admin removal: `3`
- [x] admin_counter after admin removal: `2`
- [x] roster[0] is Admin:3 (swapped to front): `[11, 186, 88, 231, 12, 140, 101, 83, 124, 89, 225, 252, 84, 204, 171, 95, 179, 181, 77, 55, 63, 190, 63, 158, 241, 250, 218, 73, 11, 10, 77, 239]`
- [x] roster[1] is Admin:2: `[28, 242, 73, 158, 42, 11, 21, 230, 49, 113, 11, 151, 42, 76, 176, 220, 108, 23, 253, 158, 224, 176, 116, 148, 76, 67, 186, 116, 195, 61, 100, 194]`
- [x] roster[2] is Member:2 (left-shifted): `[54, 242, 255, 15, 0, 118, 252, 81, 81, 29, 60, 22, 196, 229, 67, 59, 230, 241, 27, 201, 103, 25, 202, 11, 204, 12, 37, 240, 77, 229, 166, 19]`

### Remove Admin:3 too (proposal created by Admin:2 this time)

- [x] num_members at the end: `2`
- [x] admin_counter at the end: `1`
- [x] roster[0] is Admin:2 (sole admin): `[28, 242, 73, 158, 42, 11, 21, 230, 49, 113, 11, 151, 42, 76, 176, 220, 108, 23, 253, 158, 224, 176, 116, 148, 76, 67, 186, 116, 195, 61, 100, 194]`
- [x] roster[1] is Member:2: `[54, 242, 255, 15, 0, 118, 252, 81, 81, 29, 60, 22, 196, 229, 67, 59, 230, 241, 27, 201, 103, 25, 202, 11, 204, 12, 37, 240, 77, 229, 166, 19]`
