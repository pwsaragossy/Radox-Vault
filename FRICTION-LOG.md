# Friction log

What slowed us down while using Caatinga (`@caatinga/cli` 3.14.0, with Stellar CLI 30.0.1): what blocked, what it cost, how we got past it and what would close it.

Times are wall clock, UTC, 2026-12-06, between the failing command and the first command that got past it, taken from the build session's work log. Deploy and wire times can be checked against the Horizon history of the deploy account `GASREAMWK32MG6LTCLBSM35QGXV5OFRMNBKLNAST2OXHKGEPGIVLMJYQ`. Behaviour was checked against the 3.14.0 code installed from `package-lock.json` (`@caatinga/cli`, `@caatinga/core`). The first `ctg doctor` output is in [docs/doctor-first.txt](docs/doctor-first.txt).

| # | Where | Cost |
|---|---|---|
| 1 | Stellar CLI version warning | noise, no time lost |
| 2 | no artifacts file in an existing repo | under 1 min, 1 failed deploy |
| 3 | `C…` addresses and numbers read as identity aliases | about 3 min with #4, 2 extra redeploys |
| 4 | `ctg wire` cannot resume | about 2.5 of the 3 min above |
| 5 | no transaction hashes | under 1 min, 1 extra script |
| 6 | `ctg rollback` after an in-place upgrade | no failed command; under 3 min to prepare another route |
| 7 | one smoke for a fresh and a used deploy | under 1 min, 1 failed `ctg ci run` |
| 8 | `ctg ci run --source` not passed to doctor | no time lost |
| 9 | optional frontend reported as a failure | no time lost; doctor never reads clean |

## 1. The version warning repeats on every call

- **Blocked:** nothing. Stellar CLI 30.0.1 is newer than the last tested 28.0.0, and the warning prints again for each internal CLI check: one `ctg smoke` with 24 reads printed it 24 times.
- **Cost:** no time; the real output is buried.
- **Got past it:** ignored it. Pinning the CLI to 28 would mean not testing on the version we use.
- **Would close it:** print the warning once per `ctg` process.

## 2. No way to start the artifacts file in an existing repo

- **Blocked:** `ctg deploy` stopped with `caatinga.artifacts.json was not found` (`CAATINGA_ARTIFACT_NOT_FOUND`). This repo did not start from `ctg init`, and the hint says `Run ctg init, or create the artifacts file`. `ctg init` creates a new project folder, and nothing prints the shape of the file.
- **Cost:** under 1 min (07:59:09 to 07:59:20): one failed deploy and a throwaway project to read the shape of an empty file.
- **Got past it:** wrote the empty v2 skeleton by hand (project name, `version: 2`, no contracts in it). Every contract entry in the file was written by `ctg`. [scripts/fresh-artifacts.mjs](scripts/fresh-artifacts.mjs) does the same for a new copy.
- **Would close it:** `ctg deploy` creates the empty file when it is missing, or a `ctg artifacts init` command, and the hint names it.

## 3. Contract addresses and numeric strings are treated as identity aliases

- **Blocked:** in `postDeploy` args (the same check runs for `ctg invoke` and `ctg read`, which have `--no-resolve-aliases`; hooks have no such option), a string of letters, digits, `_` or `-` that is not a `G…` address is looked up as a CLI identity. That includes `C…` contract addresses, even the ones Caatinga's own `${contracts.X.contractId}` resolves to, and numbers written as strings (`"5000000"`). The error is `CAATINGA_ADDRESS_ALIAS_UNRESOLVED`. `deployArgs` are not affected, so the same placeholder works in a constructor and fails in a hook.
- **Cost:** about 3 min (08:00:26 to 08:03:28) and two full redeploys of the seven contracts (see #4).
- **Got past it:** the error hint suggests a leading backslash, which works (`lit()` in [caatinga.config.ts](caatinga.config.ts)); amounts are now numbers, not strings.
- **Would close it:** accept `C…` as an address (the code has a `G…` pattern only), leave all-digit strings alone, and give hooks the same opt-out as `--no-resolve-aliases`.

## 4. A wire that fails halfway cannot be resumed

- **Blocked:** hooks run one by one and each one's args are checked just before it is sent, so a bad arg in hook 2 leaves hook 1 applied on-chain. The deploy output says `Recover with: ctg wire`, but `ctg wire` starts again from hook 1, and our contract refuses a second `initialize` (`AlreadyInitialized`).
- **Cost:** about 2.5 min (08:01:00 to 08:03:28): `ctg deploy --force` twice, 14 contracts left unused on testnet.
- **Got past it:** `ctg deploy --force` for a clean graph. For offering C, added later, `ctg deploy vault_c --no-wire` and a script that wires it ([scripts/upgrade-demo.mjs](scripts/upgrade-demo.mjs)); D and E the same way. Once every hook's args were right, all five offerings (15 contracts, 14 hooks) deployed and wired in one `ctg deploy` with no failure on 2026-12-10 ([docs/one-graph-run.md](docs/one-graph-run.md)): the friction is about recovering from a failed hook, not about the graph's size.
- **Would close it:** check the args of every hook before the first transaction, and add `ctg wire --from <contract.method>`.
- **Contributed:** [Dione-b/caatinga#390](https://github.com/Dione-b/caatinga/pull/390) adds `ctg wire --from <contract.method>`, which resumes wiring at the hook that failed, and makes `ctg deploy` and `ctg wire` print that exact command, tested on testnet; checking every hook's args before the first transaction is left for a follow-up. Merged by the maintainer on 2026-12-10, released in `@caatinga/cli` 3.16.0.

## 5. Caatinga does not report transaction hashes

- **Blocked:** we wanted a hash for every step. `ctg deploy`, `ctg wire` and `ctg upgrade` print none, and the artifacts file stores none. When a function returns a value, `ctg invoke` prints only the CLI's standard output, so the hash Stellar CLI writes to standard error is dropped.
- **Cost:** under 1 min (08:20:17 to 08:20:54): one extra script.
- **Got past it:** [scripts/testnet-hashes.mjs](scripts/testnet-hashes.mjs) reads each call's hash from Horizon. An earlier version of this item said Stellar CLI 30 does not print the hash. That was wrong: it does, on standard error, and our own run script discarded it.
- **Would close it:** print the hash after each submitted transaction and record the deploy and upgrade hashes in `caatinga.artifacts.json`.
- **Contributed:** [Dione-b/caatinga#389](https://github.com/Dione-b/caatinga/pull/389) makes `ctg invoke` print the hash and explorer link of every submitted call (part of issue #385), tested on testnet; deploy and upgrade hashes are left for a follow-up. Merged by the maintainer on 2026-12-10, released in `@caatinga/cli` 3.16.0.

## 6. `ctg rollback` cannot undo an in-place upgrade

- **Blocked:** `ctg upgrade` keeps the contract ID. `ctg rollback` is described as a logical rollback to a prior contract ID, and `ctg rollback --to <that same ID>` returns the artifacts unchanged and still reports `Artifact rollback complete`. It warns `On-chain state unchanged`, but the recorded WASM hash did not change either: both stayed on v2 ([docs/upgrade-run.md](docs/upgrade-run.md)).
- **Cost:** no failed command: we read the code before the run, so this one is preparation time, not time between a failure and a fix. Under 3 min for the other route (10:58:29 to 11:00:48, which also covered a v2 test).
- **Got past it:** saved the v1 WASM before building v2 (`deploy/wasm/`) and ran `ctg upgrade vault_c --no-build --expected-hash <v1>` with `VAULT_C_WASM` pointing at it.
- **Would close it:** the history already holds the previous `wasmHash` with `upgradeType: "in-place"`. A `ctg rollback --wasm-hash <hash>` could call the contract's upgrade with it; until then, rolling back to the current ID should fail, not report success.

## 7. One smoke cannot describe both a fresh and a used deploy

- **Blocked:** each smoke read has one `expect`. Once offering A was Settled and B Recovered, `state == "0"` no longer held.
- **Cost:** under 1 min to a green run again (12:46:11 to 12:46:48): one failed `ctg ci run`, 2 of 8 reads.
- **Got past it:** the state read now accepts any known vault state (`matches`). Later, in a review (12:57), we made the other reads stricter: each vault's `links` lists its recorded sale, distributor and settlement, and each sale pays its own vault. Smoke no longer tells which stage a deploy is in.
- **Would close it:** named smoke sets, for example `ctg smoke --profile fresh` and `--profile settled`.

## 8. `ctg ci run --source` does not reach its doctor step

- **Blocked:** nothing. The doctor inside `ci run` reports `source identity (skipped — no --source provided)` although `--source` was passed. In the code, `ci run` forwards `--source` to smoke but not to doctor.
- **Cost:** no time.
- **Got past it:** the standalone `ctg doctor --source rcl-admin` checks the identity ([docs/doctor-final.txt](docs/doctor-final.txt)).
- **Would close it:** pass `--source` to the doctor step.

## 9. An optional frontend is reported as a failure

- **Blocked:** nothing ran differently, but `ctg doctor` can never read clean for this project. Caatinga's own config docs mark `frontend` as optional, and this project has no frontend on purpose. Still, doctor prints `✗ <contract> — bindings unknown (frontend bindings are not configured)` for every contract ([docs/doctor-final.txt](docs/doctor-final.txt)), `ctg status` warns once per contract, and `--strict` (also `ctg ci run --strict`) fails on it.
- **Cost:** no time lost; every doctor run carries one ✗ per contract that is not a problem, which hides the ones that are.
- **Got past it:** ran doctor and CI without `--strict`, and the README explains the ✗ lines.
- **Would close it:** report bindings as skipped when no frontend is configured, and keep ✗ for configured bindings that are stale or missing.
- **Contributed:** [Dione-b/caatinga#391](https://github.com/Dione-b/caatinga/pull/391) does exactly that in `ctg doctor` and `ctg status`, shown before and after on a testnet project. Approved and merged by the maintainer on 2026-12-10, released in `@caatinga/cli` 3.16.0.
