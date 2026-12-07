# Samples

Small, self-contained inputs used in screenshots and manual testing.

- `files/` — two versions of a tiny Rust inventory module.
- `merge/` — base, ours and theirs with one real conflict and clean changes.
- `trees/` — before/after directory trees for the Folders tab.

Try them:

```bash
cleave samples/files/left.rs samples/files/right.rs
cleave --merge samples/merge/base.rs samples/merge/ours.rs samples/merge/theirs.rs
cleave --folders samples/trees/before samples/trees/after
```
