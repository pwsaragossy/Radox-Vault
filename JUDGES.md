# For the judges

Verified on 2026-12-10 with `npm run verify` (no keys needed): 134 of 134 cited testnet
transactions successful, 30 of 30 deployed contracts (two deploys of the 15) running
exactly the recorded WASM, and 3 of 3 cited mainnet transactions successful. Each claim below links to its file.

## Summary

1. **Track: Multi-Contract & Composable DeFi.** Four contracts work together. All five
   offerings, **15 contracts, deploy and wire as one graph with a single `ctg deploy`**:
   15 deployed, 14 `postDeploy` hooks applied, `ctg smoke` 40 reads passed, recorded on
   2026-12-10 ([docs/one-graph-run.md](docs/one-graph-run.md)). The lifecycle runs
   happened on an earlier, staged deploy of the same five offerings, with other contract
   IDs (A and B as one graph, then C, D
   and E added one vault at a time and wired by script, FRICTION-LOG item 4); both
   deploys are in `caatinga.artifacts.json` and both are checked by `npm run verify`.
2. **The four contracts:** `token_sale` (investors buy in), `repayment_vault` (holds the
   money and enforces the loan's rules), `yield_distributor` (pays interest) and
   `maturity_settlement` (repays principal and burns the tokens).
3. **On Stellar testnet:** 15 contracts deployed for five loans, and full loan lifecycles
   run with signed transactions; the five offerings deployed again, all 15 contracts in
   one graph. 134
   transaction hashes are cited in this repository.
4. **Verified:** on 2026-12-10, `npm run verify` found 134 of 134 cited testnet
   transactions successful, 30 of 30 deployed contracts (both deploys) on-chain running
   exactly the WASM recorded in `caatinga.artifacts.json`, and 3 of 3 cited mainnet transactions
   successful. Anyone can rerun it.
5. **Caatinga is used across the whole lifecycle:** build, dependency graph, wiring,
   smoke reads, in-place upgrade, CI, doctor and status.
6. **We contributed back to Caatinga: three pull requests, each from a friction we hit.**
   [Dione-b/caatinga#390](https://github.com/Dione-b/caatinga/pull/390) adds
   `ctg wire --from`, so a wire that fails halfway resumes at the failed hook instead of
   restarting from hook 1 (proved on testnet);
   [Dione-b/caatinga#389](https://github.com/Dione-b/caatinga/pull/389) makes `ctg invoke`
   print the hash and explorer link of each submitted transaction;
   [Dione-b/caatinga#391](https://github.com/Dione-b/caatinga/pull/391) makes `ctg doctor`
   report frontend bindings as skipped, not failed, when no frontend is configured, as
   Caatinga's own docs call it optional. **The Caatinga maintainer merged all three on
   2026-12-10, and they ship in `@caatinga/cli` 3.16.0** (npm tag `next`). The video was recorded
   before the merge and shows them as open.
7. **Production-grade origin:** three of the four contract families already run on
   Stellar mainnet at Radox (versions differ: `token_sale` is v8 here, v7 on mainnet),
   tracked with Caatinga. The fourth, the vault, is new.

## What was built in the hackathon

The repository starts with one import commit (2026-12-05) of three Radox contracts,
byte-identical to their public source ([PRE-EXISTING.md](PRE-EXISTING.md)). Their
contract code is not changed anywhere after that. Everything below was written during
the hackathon, in the 51 commits that follow the license commit (2026-12-05 to 2026-12-10).

| New in the hackathon | Size | Where |
|---|---|---|
| `repayment_vault`, the contract that composes the other three (v3) | 808 lines | [contracts/repayment_vault/src/lib.rs](contracts/repayment_vault/src/lib.rs) |
| Its unit tests, including cross-contract authorization and the pro-rata coupon | 56 tests, 1,180 lines | `contracts/repayment_vault/src/test.rs` |
| Integration test of the four contracts together, both coupon paths | 2 tests | [integration/tests/lifecycle.rs](integration/tests/lifecycle.rs) |
| The Caatinga graph: dependencies, 14 wiring hooks, 40 smoke reads | 292 lines | [caatinga.config.ts](caatinga.config.ts) |
| Testnet setup, lifecycle runs, upgrade demo, pro-rata run, TTL renewal, `verify` | 1,124 lines | [scripts/](scripts/) |
| Every testnet deploy and run: 30 contracts, 134 cited transactions | | [docs/](docs/), [caatinga.artifacts.json](caatinga.artifacts.json) |
| Friction log, 9 items, and 3 pull requests to Caatinga | | [FRICTION-LOG.md](FRICTION-LOG.md) |

| Imported, unchanged | Tests | Why reuse it |
|---|---|---|
| `token_sale`, `yield_distributor`, `maturity_settlement` | 284, all passing | the track is about composing contracts; these three already run on Stellar mainnet, so the new vault composes production code rather than mock-ups |

## Track rules and deliverables, one by one

| The track asks for | Where it is |
|---|---|
| At least three contracts with real cross-contract calls | four: the vault calls the sale (`get_raise`), the distributor (`distribute`) and the settlement (`deposit`), which move USDC out of the vault ([README → Architecture](README.md#architecture)) |
| Deployment order and wiring in the Caatinga configuration | `dependsOn`, `${contracts.X.contractId}` and `postDeploy` in [caatinga.config.ts](caatinga.config.ts) |
| Caatinga's multi-contract deployment and `ctg wire` | all 15 contracts in one `ctg deploy` with its `postDeploy` wiring, recorded: [docs/one-graph-run.md](docs/one-graph-run.md); [README → How Caatinga is used](README.md#how-caatinga-is-used), [docs/metrics.md](docs/metrics.md) |
| Tests covering cross-contract authorization | [README → Composability risks](README.md#composability-risks) names them: `pay_coupon_with_only_the_admin_signing`, `only_the_borrower_pays_in_and_must_sign_the_vault_call` and the per-role tests in `contracts/repayment_vault/src/test.rs`, plus [integration/tests/lifecycle.rs](integration/tests/lifecycle.rs) |
| Composability risks, including dependency upgrades and reentrancy | [README → Composability risks](README.md#composability-risks) |
| Public GitHub repository | this one, Apache-2.0 |
| Smart contract architecture diagram | [README → Architecture](README.md#architecture): money flow and the Caatinga build graph |
| `caatinga.config.ts` and generated deployment artifacts | [caatinga.config.ts](caatinga.config.ts), [caatinga.artifacts.json](caatinga.artifacts.json) |
| Reproducible clean deployment procedure | [README → Run it from zero](README.md#run-it-from-zero); all 15 deployed from zero and wired in one `ctg deploy` on 2026-12-10 ([docs/one-graph-run.md](docs/one-graph-run.md)) |
| Testnet demonstration with consistent `ctg status` output | both deploys recorded on 2026-12-10, `ctg status` listing all 15 contracts and `ctg smoke` passing 40 reads: one graph [docs/recordings/one-graph-status-smoke.typescript](docs/recordings/one-graph-status-smoke.typescript), staged [docs/recordings/ctg-status-smoke.typescript](docs/recordings/ctg-status-smoke.typescript); and `npm run verify` above |
| Demo video, at most 3 minutes | linked in the submission |
| Caatinga friction log | [FRICTION-LOG.md](FRICTION-LOG.md) |

## Criterion 1: Caatinga use (30 points)

- **Dependency graph.** Each vault depends on its sale, the distributor and its
  settlement; Caatinga deploys them in that order and passes each contract ID into the
  next constructor with `dependsOn` and `${contracts.X.contractId}`. File:
  [caatinga.config.ts](caatinga.config.ts).
- **Wiring after deploy.** `postDeploy` hooks initialize each settlement, create each
  sale with the vault as the receiver of the money, and configure each vault's loan
  terms: 14 hooks for the five offerings in the one-graph deploy
  ([docs/one-graph-run.md](docs/one-graph-run.md)); in the staged deploy only A and B
  were wired by hooks, C, D and E by script. File:
  [caatinga.config.ts](caatinga.config.ts).
- **Smoke reads.** 18 reads on a fresh deploy of A and B and 40 on each recorded 15-contract deploy; each checks
  that one contract points to the right other contract. Files:
  [docs/metrics.md](docs/metrics.md),
  [docs/recordings/ctg-status-smoke.typescript](docs/recordings/ctg-status-smoke.typescript).
- **In-place upgrade.** `ctg upgrade` moved a live vault from v1 to v2 and back, same
  contract address, stored data intact, in a run of 18 transactions, none failed. File:
  [docs/upgrade-run.md](docs/upgrade-run.md). Later, `ctg upgrade` moved `vault_b` of
  the one-graph deploy from v2 to v3, again in place:
  [docs/pro-rata-run.md](docs/pro-rata-run.md).
- **CI.** `ctg ci run` runs inside [scripts/ci.sh](scripts/ci.sh) and the GitHub
  workflow [.github/workflows/ci.yml](.github/workflows/ci.yml).
- **Doctor.** `ctg doctor` went from `blocked` on the first run to `ready` on the final
  run. Files: [docs/doctor-first.txt](docs/doctor-first.txt),
  [docs/doctor-final.txt](docs/doctor-final.txt).
- **Speed.** About 47 minutes from the start of work to the first deploy transaction,
  and about 4 more minutes to the full graph of offerings A and B (seven contracts). The
  one-graph deploy of all 15, wired, took 2 min 49 s. Files:
  [docs/metrics.md](docs/metrics.md), [docs/one-graph-run.md](docs/one-graph-run.md).

## Criterion 2: Technical quality (25 points)

- **Tests.** 56 unit tests for the new vault and 284 tests for the three imported
  contracts, all passing. Integration test of the four contracts together, where period 0
  is paid with the admin's split and period 1 with the split the vault computes from the
  real sale's token balances:
  [integration/tests/lifecycle.rs](integration/tests/lifecycle.rs).
- **Real network runs.** Every step of the loan lifecycle on testnet, with its hash:
  [docs/testnet-run.md](docs/testnet-run.md),
  [docs/testnet-run-d.md](docs/testnet-run-d.md),
  [docs/testnet-run-e.md](docs/testnet-run-e.md), and the first coupon paid pro rata by
  vault v3, 0.3 and 0.2 USDC of a 0.5 USDC coupon to holders of 6 and 4 tokens:
  [docs/pro-rata-run.md](docs/pro-rata-run.md). The runs also record the calls the
  contracts refused, such as releasing the money before the target was reached or by
  the wrong signer.
- **One-command verification.** [scripts/verify.mjs](scripts/verify.mjs), result above.
- **Honest limits.** The trust model and the known limits are written in the README,
  not hidden: [README → Trust model](README.md#trust-model),
  [README → Known limits](README.md#known-limits).

## Criterion 3: Innovation and relevance (20 points)

- **The problem.** In a private loan, someone has to hold the investors' money between
  the raise and the payments. Here a contract holds it, on a public network.
- **What the vault enforces.** The order of events and who may trigger each: only the
  trustee releases the money, only to the borrower, and only after the target closed.
  Since v3 the vault can also compute who is paid how much: `pay_coupon_pro_rata`
  reads each listed holder's token balance through the sale and pays
  `coupon × balance / principal`, refusing a list that leaves out any token or repeats an
  address. The admin still lists the holders and triggers each payment, and keeps the
  manual `pay_coupon` for what a formula cannot express (tax withholding, a frozen
  holder, a clawback), as the [Trust model](README.md#trust-model) states. Run on
  testnet for one period: [docs/pro-rata-run.md](docs/pro-rata-run.md).
- **The composition is the new part.** Four independent contracts become one loan that
  can be deployed, upgraded and checked as a unit, through one Caatinga graph.
- **Relevance.** The three imported contract families already run on Stellar mainnet at
  Radox: [PRE-EXISTING.md → Already in production](PRE-EXISTING.md#already-in-production).

## Criterion 4: Demo and documentation (15 points)

- **What the video shows** (under 3 minutes): the four contracts and how Caatinga
  deploys and connects them; one loan of 100,000 USDC on testnet from raise to
  repayment, with the transaction hashes on screen (from
  [docs/testnet-run-d.md](docs/testnet-run-d.md)); the vault upgrade; the CI run; and
  the pull request sent to Caatinga. Its terminal scenes are real recordings, kept in
  [docs/recordings/](docs/recordings/).
- **Run it yourself:** [README → Run it from zero](README.md#run-it-from-zero).
- **Numbers:** [docs/metrics.md](docs/metrics.md).

## Criterion 5: Friction log (10 points)

- [FRICTION-LOG.md](FRICTION-LOG.md) has 9 items. Each one says what blocked us, what it
  cost, how we got past it, and the fix we propose for Caatinga.
- Three items became pull requests to Caatinga: item 4 →
  [#390](https://github.com/Dione-b/caatinga/pull/390), item 5 →
  [#389](https://github.com/Dione-b/caatinga/pull/389), item 9 →
  [#391](https://github.com/Dione-b/caatinga/pull/391) (all three merged by the maintainer on 2026-12-10, released in 3.16.0).

## Questions a careful reviewer may ask

- **Did the project exist before the hackathon?** Partly, and it is declared. Three
  contracts are imported from Radox with their source unchanged; only their
  `rust-toolchain.toml` was raised to match the new contract. New in the hackathon: the
  vault, the Caatinga graph and wiring, the integration test, every script and every
  testnet run. Details: [PRE-EXISTING.md](PRE-EXISTING.md).
- **Was the Git history changed?** Once, before publication, only to remove a local
  machine path from two documentation files. No contract, test or deploy record
  changed. Every old and new commit hash is listed in
  [docs/history-redaction.md](docs/history-redaction.md).
- **Does `ctg rollback` undo the upgrade?** No. It restores an earlier contract ID in
  the artifacts file, so the on-chain rollback was done with `ctg upgrade` and the saved
  v1 WASM. Reported as item 6 of [FRICTION-LOG.md](FRICTION-LOG.md).
- **Why does the final doctor show ✗ lines?** They are expected: frontend bindings are
  not configured because there is no frontend, and vaults A, B and C of the staged deploy
  run v1 while the source was v2 (it is v3 now). The final status is `ready`.
