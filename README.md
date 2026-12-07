# radox-credit-lifecycle

A private-credit offering on Soroban, from raise to repayment or default, with
four contracts that [Caatinga](https://github.com/Dione-b/caatinga) builds,
deploys, wires, smoke-tests, upgrades and checks in CI.

Built for the Caatinga Bounties hackathon, Multi-Contract track. Three of the
contracts existed before the event and are imported unchanged; the fourth,
`repayment_vault`, is new. [PRE-EXISTING.md](PRE-EXISTING.md) says exactly which
is which.

## What it does

One offering is one vault. Investors buy a security token in an escrow sale;
the money lands in the vault, a trustee releases it to the borrower, the
borrower pays coupons and principal back into the vault, and the vault pays the
holders. If the borrower misses a payment past its grace, the trustee declares
default and the vault sends what is left to the holders pro rata.

| Contract | Role | Origin |
|---|---|---|
| `token_sale` | Escrow raise: buyers pay USDC, claim the token when the target closes | imported unchanged |
| `yield_distributor` | Pays a coupon to many holders in one call (shared by all offerings) | imported unchanged |
| `maturity_settlement` | Pays principal back and burns the token (clawback) | imported unchanged |
| `repayment_vault` | Holds the raise, the trustee rules, the schedule and the state machine | **new** |

Vault states: `0` Raising → `1` Funded → `2` Disbursed → `3` Repaying →
`4` Matured → `5` Settled, or `6` Defaulted → `7` Recovered (`8` Refunding
if the raise fails). v2 adds `extend_grace`: the trustee can grant a period more
grace before default, cumulative and capped at about 30 days.

## How Caatinga is used

| Caatinga feature | Where |
|---|---|
| Dependency graph with `dependsOn` and `${contracts.X.contractId}` in `deployArgs` | each vault takes its sale, the distributor and its settlement in its constructor ([caatinga.config.ts](caatinga.config.ts)) |
| `postDeploy` wiring (`ctg wire`) | `settlement.initialize`, `sale.create` with the vault as the receiving company, `vault.configure` with the terms, for each offering |
| `smoke.reads` with `matches`, `contains` | 24 reads over all nine contracts: each vault links to its own sale, the distributor and its settlement, each sale pays into its own vault; they hold for a fresh deploy and after the full run |
| `ctg build` with `buildFeatures` | every contract builds with `--no-default-features --features testnet` |
| `ctg upgrade` | vault v1 → v2 in place, same contract ID, storage intact |
| `ctg rollback` | tried; it only rewrites the artifacts file, so the on-chain rollback is `ctg upgrade` with the saved v1 WASM ([FRICTION-LOG.md](FRICTION-LOG.md) #6) |
| `ctg ci run` | doctor + smoke, inside [scripts/ci.sh](scripts/ci.sh) and [the workflow](.github/workflows/ci.yml) |
| `ctg status`, `ctg doctor` | first run [docs/doctor-first.txt](docs/doctor-first.txt), final run [docs/doctor-final.txt](docs/doctor-final.txt) |

Time to first deploy, commands used and skipped, and versions: [docs/metrics.md](docs/metrics.md).

## Proof on testnet

All on Stellar testnet, every step a signed transaction with its hash:

- **Full cycle, offering A**: raise 10 USDC, release, two coupons, maturity,
  principal back, tokens burned, state Settled. [docs/testnet-run.md](docs/testnet-run.md)
- **Default path, offering B**: release 9 of 10, no payment, default declared
  after due + grace, the 1 USDC reserve paid 60/40, state Recovered. Same file.
- **Upgrade and rollback, offering C**: v1 → v2 by `ctg upgrade`, `extend_grace`
  holds default back, back to v1 on-chain, which drops the extension.
  [docs/upgrade-run.md](docs/upgrade-run.md), terminal recording in
  [docs/recordings/](docs/recordings/) (replay on macOS: `script -p docs/recordings/upgrade-rollback.typescript`).

The three recorded vaults run v1 on-chain: A and B were deployed before v2
existed, and C was rolled back to v1 at the end of the demo. The source in this
repository is v2, so a fresh `ctg deploy` creates v2 vaults; the v1 and v2 WASM
used on testnet are kept in [deploy/wasm/](deploy/wasm/).

The deployed contract IDs and WASM hashes are in
[caatinga.artifacts.json](caatinga.artifacts.json).

## Run it from zero

Requirements: Rust (each contract pins 1.91.1 in `rust-toolchain.toml`; rustup
reads it; install it once with `rustup toolchain install 1.91.1 --target wasm32v1-none,wasm32-unknown-unknown`), Node 22+ (`@caatinga/cli` requires it), and
[Stellar CLI](https://developers.stellar.org/docs/tools/cli/install-cli) 30.0.1.

```bash
git clone <this repo> && cd radox-credit-lifecycle
npm ci --ignore-scripts          # @caatinga/cli 3.14.0, pinned
bash scripts/ci.sh               # 318 unit tests, integration test, ctg ci run against the recorded deploy
```

`scripts/ci.sh` reads the deploy already recorded in `caatinga.artifacts.json`.
To deploy your own copy on testnet:

```bash
node scripts/fresh-artifacts.mjs      # empty artifacts file (the recorded one stays in Git)
node scripts/setup-testnet.mjs        # 6 CLI identities, token issuer with clawback, SACs, trustlines, testnet USDC
node scripts/schedule.mjs 150 210 12  # due ledgers ~12 and ~17 min ahead, 12 ledgers of grace
npx ctg build
npx ctg deploy --network testnet --source rcl-admin   # 7 contracts, wired by postDeploy
npx ctg smoke --network testnet --source rcl-admin
node scripts/lifecycle.mjs            # offering A full cycle and offering B default; waits for the due ledgers
```

Upgrade and rollback on a third offering, with a period still open:

```bash
WITH_OFFERING_C=1 VAULT_C_WASM=deploy/wasm/repayment_vault_v1.wasm \
  npx ctg deploy vault_c --network testnet --source rcl-admin --no-wire
node scripts/upgrade-demo.mjs         # ~7 min: v1 -> v2, extend_grace, v2 -> v1
```

The CI smoke reads the live testnet deploy, so a testnet reset turns it red
until the contracts are deployed again with the steps above.

`node scripts/testnet-hashes.mjs <ISO start time>` lists every call the run
identities signed since then, with its transaction hash (see
[FRICTION-LOG.md](FRICTION-LOG.md) #5).

**Keys.** Signing stays with the Stellar CLI identities (`rcl-admin`,
`rcl-trustee`, `rcl-borrower`, `rcl-inv1`, `rcl-inv2`, `rcl-treasury`) in the
CLI's own store. The repository holds public addresses only
([deploy/testnet.json](deploy/testnet.json)); there is no `.env`.

## Known limits

- `PaidIn` and `Distributed` per period live in persistent storage and get
  about 30 days of TTL when written; `extend_ttl` bumps only the instance. A
  loan with periods months apart needs those entries extended (or restored)
  before maturity.
- After `declare_default`, `recover` needs a balance in the vault. A default
  with the vault already empty stays in Defaulted with nothing to recover.
- Offering C reuses `settlement_a`: it exists only for the upgrade demo and
  never reaches settlement.

## Repository

```
contracts/          token_sale, yield_distributor, maturity_settlement (imported), repayment_vault (new)
integration/        the four contracts as WASM in one test: full cycle and default path
caatinga.config.ts  the graph, wiring and smoke reads
deploy/             public testnet addresses, ledger schedule, saved v1/v2 vault WASM
scripts/            setup, schedule, lifecycle, upgrade demo, hashes, CI
docs/               testnet runs with hashes, first and final ctg doctor, metrics, terminal recording
FRICTION-LOG.md     what slowed us down in Caatinga, and how we got past it
```

## License

Apache-2.0, see [LICENSE](LICENSE) and [NOTICE](NOTICE).
