# History redaction before first publication

Before this repository was first published (the redaction ran on 2026-12-09), two files in its history
contained the absolute path of the development machine's working folder, which named
the local user account. Only those two files were changed, in every commit that held
them, with `git filter-branch --tree-filter`:

- `docs/upgrade-run.md`
- `docs/recordings/upgrade-rollback.typescript`

The machine path was replaced by `./` (or `.`), the same form commit `Upgrade recording:
local paths shown as ./` already used in the working tree. No other file, commit
message, author, author date or committer date changed; the commit count is the same
(28 before this note). Commits before `Testnet proof: vault v1 -> v2 (ctg upgrade)` keep
their original hashes.

Because a commit hash covers its whole tree, the 14 commits from that one onward have
new hashes. Some files written by tools at the time cite the old hashes and were **not**
edited by hand:

- `caatinga.artifacts.json` (`gitCommit`, written by `ctg deploy`) cites `40cd5db…` and
  `3772e4e…` for offerings D and E. `10a139d…`, `b81b44b…` and `f09b323…` are unchanged.
- `docs/doctor-final.txt` cites `228f0bd`.

Old hash → new hash, in order:

| old | new |
|---|---|
| `79dc89a2ceb526e78c4c05c1db18213fa1e491f8` | `3b8db9986396cdc62a28fd120c45acd2821e3cf9` |
| `7d14df90044261ccc91cd3febde15aa4ded35628` | `fe87181fc5e90475b926558e5b550915fa6734ef` |
| `7bf820ccecc4f3a804ab91b9ffe5d188236eb684` | `c50660c00d73d59b48776d7f5b013666bf320223` |
| `228f0bd47196847291a01fa271f1b8d401a4c3df` | `0568676cb75e88752095a006cd21ad50bad9f790` |
| `3806dab5cf04a09d23926a5ad0fbad20f4aa19c2` | `f3525f74d5c79779013da30a1b94c5ea12ab0fd1` |
| `547f7ae9b09e4062a4783bfd270d4652509b5e1b` | `6bd8edbd9c99855b9138643484b5fa3296ed0605` |
| `3eda5198ad48cd5cb8c24a1ec9e0d6d0c8259317` | `429143859149c499abac6b006fbcbafe307265e7` |
| `2a2d2a15445cdf160535c6f76d27ed3f5d7cb093` | `bf277a70ec948d8001bdfa8b5ec927bc8b17b1da` |
| `d8420dd6e5f9db753e2ea01392b597323b631a34` | `a09f2b4ba6ef7f2712cf0e1770b59e2f73d77a70` |
| `f33ca38b4f949a500315b68c12457c2eb497d98f` | `89e4105d89ba3e3bc0915b1f5de905d90c12c52f` |
| `03a2ea7819efe38c4dcaf1194c28e1203ad84af1` | `85a17726db196451cc05c8228fe1bb67c054dcdd` |
| `40cd5dba1592070bbb8891ed173490db5a74c640` | `e3b51d0e215562bcd7d7268c3b080d557115bba2` |
| `3772e4ec465c3c6159922977d7d29aa714064d84` | `3eece5a046137620a43840d871547b66c6fc2580` |
| `254998d07dd61bf897e7fdd5227a218a2d307e2e` | `d44efceedb5bf5a5d5c0e784f05088f945f9d6b6` |
