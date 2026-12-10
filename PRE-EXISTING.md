# Pre-existing code

This repository was started during the Caatinga Bounties hackathon (December 2026).
Part of it existed before the event. This file says exactly which part, so the
new work is easy to tell apart in the Git history.

## Imported unchanged

| Path | Source | Tests at import |
|---|---|---|
| `contracts/token_sale/` | [`pwsaragossy/radox@55c76b2`](https://github.com/pwsaragossy/radox/tree/55c76b2/contracts/token_sale) | 104 |
| `contracts/yield_distributor/` | [`pwsaragossy/radox@55c76b2`](https://github.com/pwsaragossy/radox/tree/55c76b2/contracts/yield_distributor) | 55 |
| `contracts/maturity_settlement/` | [`pwsaragossy/radox@55c76b2`](https://github.com/pwsaragossy/radox/tree/55c76b2/contracts/maturity_settlement) | 125 |

The import is the first commit of this repository, and it is byte-identical to
those three directories at `55c76b2`. You can check it:

```bash
git clone https://github.com/pwsaragossy/radox.git /tmp/radox-src
git -C /tmp/radox-src checkout 55c76b2
diff -r /tmp/radox-src/contracts/token_sale contracts/token_sale
```

The contract source (`src/lib.rs`, `src/test.rs`) of these three is not changed
anywhere in this repository. The only later edits inside their directories are
listed below.

## Edits made after the import

| Commit | What changed | Why |
|---|---|---|
| aa4cc8a | `rust-toolchain.toml` in each of the three, Rust 1.86.0 to 1.91.1 | one toolchain for all four contracts; 1.91 is the minimum Rust of current soroban-sdk releases. All 284 tests pass unchanged on 1.91.1 (`docs/imported-tests.txt`) |

These three contracts come from the Radox platform, which has tracked its own contract
deployments with Caatinga since July 2026, in its private repositories.

The source repository was published as read-only ("All rights reserved").
In this repository the same code is released under Apache-2.0 by its owner.

## New in the hackathon

Everything else: `contracts/repayment_vault/`, the four-contract integration
test, `caatinga.config.ts`, `caatinga.artifacts.json` (written by Caatinga),
the CI workflow, the scripts, the README and the friction log.
