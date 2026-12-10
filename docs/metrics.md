# Metrics

Measured on 2026-12-06 from three sources: this repository's commit times, the
Horizon operations of the deploy identity `rcl-admin`
(`GASREAMWK32MG6LTCLBSM35QGXV5OFRMNBKLNAST2OXHKGEPGIVLMJYQ`), and the work log of
the build session. All times UTC.

## Time to first `ctg deploy`

| Step | Time | Source |
|---|---|---|
| Work starts | 2026-12-05 23:01 | session log |
| First `ctg doctor`, no config yet | 2026-12-05 23:10:04 | [doctor-first.txt](doctor-first.txt) |
| Pause, no work | 23:40 → 07:51 | session log |
| First `ctg deploy` transaction (WASM upload) | 2026-12-06 07:59:28 | Horizon, tx [`ea4cf67d…`](https://stellar.expert/explorer/testnet/tx/ea4cf67df2faac0be1aecfd1019083626fcf53087219365c8470c25d734db9a2) |
| Seven contracts deployed and wired | 2026-12-06 08:03:28 | Horizon, last `postDeploy` call before commit `b5caf13` |

- **About 47 minutes of work** from the start to the first deploy transaction
  (8 h 58 min on the clock, minus the 8 h 11 min pause). From the first
  `ctg doctor`: about 38 minutes.
- **About 4 minutes** from the first deploy transaction to the full graph
  deployed and wired, including the two redeploys of
  [FRICTION-LOG.md](../FRICTION-LOG.md) #3 and #4.

## Starting template

None. The project did not start from `ctg init`: three contracts were imported
from an existing codebase ([PRE-EXISTING.md](../PRE-EXISTING.md)) and the
fourth was written here. `ctg init` ran once in a throwaway folder only to read
the shape of an empty `caatinga.artifacts.json` (FRICTION-LOG #2).

## Commands

| Command | Used | How |
|---|---|---|
| `ctg doctor` | yes | first run, final run, inside `ci run` |
| `ctg build` | yes | all contracts, `buildFeatures` testnet |
| `ctg deploy` | yes | full graph, `--force` (FRICTION #3), single contract `vault_c --no-wire`; all 15 contracts in one run, 2 min 49 s ([one-graph-run.md](one-graph-run.md)) |
| `ctg wire` | yes | `postDeploy` hooks of each offering; 14 hooks for A to E in the one-graph run |
| `ctg smoke` | yes | 18 reads on a fresh deploy, 40 on each 15-contract deploy (staged and one graph) |
| `ctg upgrade` | yes | vault v1 → v2 and back, `--no-build --expected-hash` |
| `ctg rollback` | tried | only rewrites the artifacts file (FRICTION #6) |
| `ctg ci run` | yes | [scripts/ci.sh](../scripts/ci.sh) and the workflow |
| `ctg status` | yes | [doctor-final.txt](doctor-final.txt) |
| `ctg read`, `ctg inspect` | tried | read-only, on `vault_a`, while measuring; both work |
| `ctg init` | tried | throwaway folder only (see above) |
| `ctg invoke` | tried | once on 2026-12-07 (`distributor.extend_ttl`, simulated only); the run scripts call `stellar contract invoke` directly |
| `ctg regression` | no | it deploys what changed: the local vault is v2 and vaults A–C of the staged deploy are v1, so it would redeploy them and replace the recorded proof |
| `ctg generate`, `ctg sync-env` | no | no frontend in this project |
| `ctg identity` | no | CI generates a throwaway read-only identity instead of exporting one |
| `ctg estimate`, `ctg migrate`, `ctg zk`, `ctg dev` | no | not needed (`dev` is reserved in this version) |

## Versions

| Tool | Version | Note |
|---|---|---|
| `@caatinga/cli` | 3.14.0, exact pin | 3.14.1 exists (published 2026-11-30); not adopted, the project takes a release only after 14 days |
| Stellar CLI | 30.0.1 | newer than Caatinga's last-tested 28.0.0; doctor warns, everything above ran on it |
| soroban-sdk | 25.3.0 | all four contracts |
| Rust (contracts) | 1.91.1 | `rust-toolchain.toml` in each contract |
| rustc (host) | 1.99.1 | doctor output |
| Node.js | 26.14.0 | Caatinga requires 22+ |
