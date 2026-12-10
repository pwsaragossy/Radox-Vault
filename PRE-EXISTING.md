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

## Already in production

These three contract families run on Stellar **mainnet** on the Radox platform, and
Radox tracks them with Caatinga: its contracts repository,
[radox-labs/radox-contracts](https://github.com/radox-labs/radox-contracts), keeps a
`caatinga.artifacts.json` with a `mainnet` section (Caatinga in use there since July
2026). Mainnet deploys themselves are a manual hardware-wallet ceremony, not `ctg deploy`.

| Contract | Version here | Version on mainnet | Mainnet WASM | Installed on mainnet |
|---|---|---|---|---|
| `token_sale` | 8 | 7 | `524ede1c…` | [a5a1716c…](https://stellar.expert/explorer/public/tx/a5a1716c525a319e21e55dad5fbe5db74e3b249f1fed592b0950d5e23fc9bfd8) 2026-06-01 |
| `maturity_settlement` | 3 | 3 | `0f07a598…` | [3bea3f61…](https://stellar.expert/explorer/public/tx/3bea3f6165ccb5e57e36f30718ac1dca5e5be78eba4d951135f8b8f1f47d9a32) 2026-06-01 |
| `yield_distributor` | 4 | 4 | `88509c72…` | [29bdc428…](https://stellar.expert/explorer/public/tx/29bdc42817c1f5eefd44816287353809b6601d812f41f32e075c357ff65e531c) 2026-07-10, contract [CDTXAGKI…](https://stellar.expert/explorer/public/contract/CDTXAGKIABYIKCRBD5CBEDYLVYZEEL5R5P4JT25AS4QHQFY2UGLTIMNX) |

The version numbers are each contract's `version()` constant. Byte identity between the
code here and the mainnet WASM is not claimed: mainnet builds use the `mainnet` feature
and an older toolchain. Checked 2026-12-10: the three transactions are successful on
mainnet Horizon, and the WASM fetched from `CDTXAGKI…` hashes to `88509c72…`.

The source repository was published as read-only ("All rights reserved").
In this repository the same code is released under Apache-2.0 by its owner.

## New in the hackathon

Everything else: `contracts/repayment_vault/`, the four-contract integration
test, `caatinga.config.ts`, `caatinga.artifacts.json` (written by Caatinga),
the CI workflow, the scripts, the README and the friction log.
