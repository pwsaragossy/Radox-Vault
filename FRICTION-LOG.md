# Friction log

What slowed us down while using Caatinga (`@caatinga/cli` 3.14.0, Stellar CLI 30.0.1), what it cost and how we got past it. The first `ctg doctor` output is in `docs/doctor-first.txt`.

| # | Command | What happened | Cost | Workaround |
|---|---|---|---|---|
| 1 | every `ctg` command | Warning on each contract: Stellar CLI 30.0.1 is newer than the last tested 28.0.0. | Noise only; build and deploy worked. | None needed. Pinning the CLI to 28 would hide the protocol we test against. |
| 2 | `ctg deploy` | `caatinga.artifacts.json was not found` in a repo that did not start from `ctg init`; the hint points to `ctg init`, which creates a new project folder instead. | One failed deploy; scaffolding a throwaway project to read the empty file's shape. | Wrote the empty v2 file by hand (`project`, `networks.testnet.contracts`, `dependencyGraph`, `version: 2`). A `ctg artifacts init` would close this. |
| 3 | `ctg deploy` → postDeploy | Any string arg is checked as a CLI identity alias. Contract addresses (`C…`), including Caatinga's own `${contracts.X.contractId}` placeholder, fail with `CAATINGA_ADDRESS_ALIAS_UNRESOLVED`; so do numbers written as strings (`"5000000"`). | Two full redeploys of the seven contracts. | Literal `C…` addresses and the JSON list for `due_ledgers` get a leading backslash (`lit()` in the config); amounts are numbers. Resolving `C…` as an address would remove the workaround. |
| 4 | `ctg wire` after a failed wire | Hooks run one by one and the arg check runs per hook, so a failure in hook 2 leaves hook 1 applied; re-running `ctg wire` repeats hook 1 and the contract refuses it (`AlreadyInitialized`). | Forced the redeploys in #3, since `initialize`/`create` run once. | `ctg deploy --force` for a clean graph. Validating every hook's args before the first transaction, or a `--from <hook>`, would make wire resumable. |
| 5 | `stellar contract invoke --send yes` (CLI 30) | The transaction hash of a sent invoke is not printed, so the run script could not log it. | One extra script. | `scripts/testnet-hashes.mjs` reads each call's hash from Horizon. |
