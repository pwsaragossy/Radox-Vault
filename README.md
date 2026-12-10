# Radox-Vault

**Judges: start at [JUDGES.md](JUDGES.md)**: every criterion answered with its evidence, and `npm run verify` to check all of it on Stellar.

A private-credit offering on Soroban, from raise to repayment or default, with
four contracts that [Caatinga](https://github.com/Dione-b/caatinga) builds,
deploys, wires, smoke-tests, upgrades and checks in CI.

Built for the Caatinga Bounties hackathon, Multi-Contract & Composable DeFi track.
Three of the contracts come from the Radox platform and are imported unchanged; the
fourth, `repayment_vault`, is new. The three run on Stellar mainnet at Radox, tracked
with Caatinga. [PRE-EXISTING.md](PRE-EXISTING.md) says exactly which is which, with the
mainnet links.

Evidence: [FRICTION-LOG.md](FRICTION-LOG.md) · [docs/metrics.md](docs/metrics.md) ·
[docs/doctor-first.txt](docs/doctor-first.txt) → [docs/doctor-final.txt](docs/doctor-final.txt) ·
[testnet runs](#proof-on-testnet), checkable in one command: `npm run verify`. The Caatinga project inside is named
`radox-credit-lifecycle` (`caatinga.config.ts`), as recorded in its artifacts.

History note: before publication, a local machine path was removed from two
documentation files; no contract, test or deploy record changed. Old → new commit
hashes: [docs/history-redaction.md](docs/history-redaction.md).

## What it does

One offering is one vault. Investors buy a security token in an escrow sale;
the money lands in the vault, a trustee releases it to the borrower, the
borrower pays coupons and principal back into the vault, and the vault pays it
out. If the borrower misses a payment past its grace, the trustee declares
default and sends what is left in the vault to the settlement contract, which
pays the holders. Since v3 the coupon split can be computed on-chain:
`pay_coupon_pro_rata` reads each listed holder's balance of the offering's token
and pays it `coupon × balance / principal`, refusing a list that leaves any token
out or names an address twice. The admin still lists the holders (a token
contract cannot enumerate them) and triggers every payment, and keeps
`pay_coupon`, with a split of the admin's own, for what a formula cannot express
(tax withholding, a frozen holder, a clawback): see [Trust model](#trust-model).

| Contract | Role | Origin |
|---|---|---|
| `token_sale` | Escrow raise: buyers pay USDC, claim the token when the target closes | imported unchanged |
| `yield_distributor` | Pays a coupon to many holders in one call (shared by all offerings) | imported unchanged |
| `maturity_settlement` | Pays principal back and burns the token (clawback) | imported unchanged |
| `repayment_vault` | Holds the raise, the trustee rules, the schedule and the state machine | **new** |

Vault states: `0` Raising → `1` Funded → `2` Disbursed → `3` Repaying →
`4` Matured → `5` Settled, or `6` Defaulted → `7` Recovered (`8` Refunding
if the raise fails). v2 adds `extend_grace`: the trustee can grant a period more
grace before default, cumulative and capped at about 30 days. v3 adds
`pay_coupon_pro_rata`.

## Architecture

Money flow and cross-contract calls, for one offering. Solid arrows move USDC or
tokens; dashed arrows are reads.

```mermaid
flowchart LR
  inv([Investors]) -- "buy: USDC" --> sale[token_sale]
  sale -- "on close: the raise<br/>(company = vault)" --> vault[repayment_vault]
  vault -. "sync_raise reads<br/>the sale state" .-> sale
  trustee([Trustee]) -- "disburse" --> vault
  vault -- "USDC, only to the borrower" --> bor([Borrower])
  bor -- "pay_in (signs the vault call)" --> vault
  vault -- "pay_coupon or pay_coupon_pro_rata<br/>→ distribute (pre-authorized transfers)" --> dist[yield_distributor]
  dist -- "coupon to the holders the admin lists:<br/>split given, or computed from balances" --> hold([Token holders])
  vault -. "pay_coupon_pro_rata reads<br/>token + balances" .-> sale
  vault -- "mature or recover → deposit<br/>(pre-authorized transfer)" --> settle[maturity_settlement]
  settle -- "settle_batch: principal,<br/>tokens burned" --> hold
```

How Caatinga builds it ([caatinga.config.ts](caatinga.config.ts)):

```mermaid
flowchart LR
  dist[distributor<br/>shared] --> vault[vault_x]
  sale[sale_x] --> vault
  settle[settlement_x] --> vault
  vault --> w1["postDeploy 1<br/>settlement_x.initialize"]
  w1 --> w2["postDeploy 2<br/>sale_x.create(company = vault_x)"]
  w2 --> w3["postDeploy 3<br/>vault_x.configure(terms)"]
  w3 --> smoke["smoke.reads<br/>vault_x.links, sale_x.get_raise, ..."]
```

Each vault takes its sale, the distributor and its settlement in its constructor
(`dependsOn` and `${contracts.X.contractId}`), so Caatinga deploys those first and
no contract ID is copied by hand. All five offerings, 15 contracts, deploy and wire
this way in a single `ctg deploy` (15 deployed, 14 `postDeploy` hooks, smoke 40 reads:
[docs/one-graph-run.md](docs/one-graph-run.md)). The lifecycle runs below happened on
an earlier, staged deploy of the same five offerings (other contract IDs): A and B as one graph, then C, D and E added
one vault at a time and wired by script ([FRICTION-LOG.md](FRICTION-LOG.md) #4).

## How Caatinga is used

| Caatinga feature | Where |
|---|---|
| Dependency graph with `dependsOn` and `${contracts.X.contractId}` in `deployArgs` | each vault takes its sale, the distributor and its settlement in its constructor ([caatinga.config.ts](caatinga.config.ts)) |
| `postDeploy` wiring (`ctg wire`) | `settlement.initialize`, `sale.create` with the vault as the receiving company, `vault.configure` with the terms, for each offering: 14 hooks for all five in one run ([docs/one-graph-run.md](docs/one-graph-run.md)) |
| `smoke.reads` with `matches`, `contains` | one set of reads per offering deployed, 18 for a fresh deploy (offerings A and B, 7 contracts) and 40 for each recorded 15-contract deploy (offerings A to E, staged and one graph): each vault links to its own sale, the distributor and its settlement, each sale pays into its own vault; they hold for a fresh deploy and after the full run |
| `ctg build` with `buildFeatures` | every contract builds with `--no-default-features --features testnet` |
| `ctg upgrade` | vault v1 → v2 in place, same contract ID, storage intact; v2 → v3 on the one-graph `vault_b` |
| `ctg rollback` | tried; it only rewrites the artifacts file, so the on-chain rollback is `ctg upgrade` with the saved v1 WASM ([FRICTION-LOG.md](FRICTION-LOG.md) #6) |
| `ctg ci run` | doctor + smoke, inside [scripts/ci.sh](scripts/ci.sh) and [the workflow](.github/workflows/ci.yml) |
| `ctg status`, `ctg doctor` | first run [docs/doctor-first.txt](docs/doctor-first.txt), final run [docs/doctor-final.txt](docs/doctor-final.txt) (2026-12-06, offerings A–C, `Status: ready`). Its ✗ lines are expected: bindings are not configured on purpose (no frontend), and `local cf61a839 vs artifact 00083fcf` means the recorded vaults run v1 while the source is v2 (see below) |

Time to first deploy, commands used and skipped, and versions: [docs/metrics.md](docs/metrics.md).

`ctg status` prints a "Bindings unknown" warning for each contract: the project has no
frontend, so no `frontend.bindingsOutput` is configured. It is expected, not an error.

### Contributed back to Caatinga

Three frictions from [FRICTION-LOG.md](FRICTION-LOG.md) became pull requests. The maintainer merged all three on
2026-12-10, and they ship in `@caatinga/cli` 3.16.0 (npm tag `next`, `npm i -g @caatinga/cli@next`):

| Pull request | What it changes |
|---|---|
| [Dione-b/caatinga#390](https://github.com/Dione-b/caatinga/pull/390) | `ctg wire --from <contract.method>` resumes wiring at the hook that failed, instead of starting again from the first one (friction 4) |
| [Dione-b/caatinga#389](https://github.com/Dione-b/caatinga/pull/389) | `ctg invoke` prints the hash and explorer link of every submitted call (friction 5) |
| [Dione-b/caatinga#391](https://github.com/Dione-b/caatinga/pull/391) | `ctg doctor` and `ctg status` report bindings as skipped when no frontend is configured (friction 9) |

The evidence in this repo was recorded with 3.14.0, pinned in [package.json](package.json). The video was
recorded before the merge, so it shows #389, #390 and #391 as open.

## Proof on testnet

Check all of it yourself, with no keys (Node 22 and the Stellar CLI, ~35 s):

```bash
npm run verify
```

It confirms that every transaction hash cited in the Markdown files here and in `docs/` exists on
testnet and succeeded (134 today), that each contract in `caatinga.artifacts.json`
(15 in the staged deploy, 15 in the one-graph deploy) is on-chain running the WASM the
artifacts record (fetched and hashed, not trusted), and that the saved v1/v2/v3 vault WASM in `deploy/wasm/` is what runs where the docs say.
Any mismatch prints ✗ and exits 1 ([scripts/verify.mjs](scripts/verify.mjs)).

All on Stellar testnet, every step a signed transaction with its hash:

- **Full cycle, offering A**: raise 10 USDC, release, two coupons, maturity,
  principal back, tokens burned, state Settled. [docs/testnet-run.md](docs/testnet-run.md)
- **Default path, offering B**: release 9 of 10, no payment, default declared
  after due + grace, the 1 USDC still in the vault paid 60/40, state Recovered. Same file.
  The 1 USDC was left only because this run released 9 of 10; see the last row of Known limits.
- **Upgrade and rollback, offering C**: v1 → v2 by `ctg upgrade`, `extend_grace`
  holds default back, back to v1 on-chain, which drops the extension.
  [docs/upgrade-run.md](docs/upgrade-run.md), terminal recording in
  [docs/recordings/](docs/recordings/) (replay on macOS: `script -p docs/recordings/upgrade-rollback.typescript`).
- **Pro-rata coupon, vault v3, offering B of the one-graph deploy**: v2 → v3 by
  `ctg upgrade`, raise of 10 USDC (6 + 4 tokens), then period 0 paid with
  `pay_coupon_pro_rata`: the vault read both balances and paid 0.3 and 0.2 USDC of the
  0.5 coupon. A duplicate holder (`#20`), a list missing a holder (`#21`) and the wrong
  signer were refused. One period only. [docs/pro-rata-run.md](docs/pro-rata-run.md)

Of the five vaults in the staged deploy, three run v1 on-chain: A and B were deployed
before v2 existed, and C was rolled back to v1 at the end of the demo. D and E were
deployed later and run v2 (WASM `cf61a839…`). The source in this repository is
v3, so a fresh `ctg deploy` creates v3 vaults. The one-graph deploy created v2 vaults; its `vault_b` was then upgraded in place to v3 (WASM `34f20946…`). The v1, v2 and v3 WASM
used on testnet are kept in [deploy/wasm/](deploy/wasm/).

The deployed contract IDs and WASM hashes are in
[caatinga.artifacts.json](caatinga.artifacts.json).

## Run it from zero

Requirements: Rust (each contract pins 1.91.1 in `rust-toolchain.toml`; rustup
reads it; install it once with `rustup toolchain install 1.91.1 --target wasm32v1-none,wasm32-unknown-unknown`), Node 22+ (`@caatinga/cli` requires it), and
[Stellar CLI](https://developers.stellar.org/docs/tools/cli/install-cli) 30.0.1.

```bash
git clone https://github.com/pwsaragossy/Radox-Vault && cd Radox-Vault
npm ci --ignore-scripts          # @caatinga/cli 3.14.0, pinned
bash scripts/ci.sh               # 328 unit tests, integration test, ctg ci run against the recorded deploy
```

`scripts/ci.sh` reads the deploy already recorded in `caatinga.artifacts.json`.
To deploy your own copy on testnet:

```bash
node scripts/fresh-artifacts.mjs      # empty artifacts file (the recorded one stays in Git)
node scripts/setup-testnet.mjs        # 6 CLI identities, token issuer with clawback, SACs, trustlines, testnet USDC
node scripts/schedule.mjs 150 210 12  # due ledgers ~12 and ~17 min ahead, 12 ledgers of grace
npx ctg build
npx ctg deploy --network testnet --source rcl-admin   # 7 contracts (A and B), wired by postDeploy; the recorded deploy has 15 (A–E)
# or all 15 (A–E) wired in one run, as run in docs/one-graph-run.md on the recorded state file
# (deploy/testnet.json, where the RCLD and RCLE tokens of offerings D and E already exist):
#   SCHEDULE_KEY=scheduleGraph node scripts/schedule.mjs 2000 4000 12
#   ONE_GRAPH=1 npx ctg deploy --network testnet-graph --source rcl-admin
#   ONE_GRAPH=1 npx ctg smoke --network testnet-graph --source rcl-admin
npx ctg smoke --network testnet --source rcl-admin
node scripts/lifecycle.mjs            # offering A full cycle and offering B default; waits for the due ledgers
```

Upgrade and rollback on a third offering, with a period still open:

```bash
WITH_OFFERING_C=1 VAULT_C_WASM=deploy/wasm/repayment_vault_v1.wasm \
  npx ctg deploy vault_c --network testnet --source rcl-admin --no-wire
node scripts/upgrade-demo.mjs         # ~7 min: v1 -> v2, extend_grace, v2 -> v1
```

Vault v3 and the pro-rata coupon, on offering B of the one-graph deploy:

```bash
ONE_GRAPH=1 node scripts/pro-rata-demo.mjs setup   # ctg upgrade vault_b to v3, raise, disburse, pay in
ONE_GRAPH=1 node scripts/pro-rata-demo.mjs pay     # waits for period 0's due ledger, then pays pro rata
```

The CI smoke reads the live testnet deploy, so a testnet reset turns it red
until the contracts are deployed again with the steps above.

`node scripts/testnet-hashes.mjs <ISO start time>` lists every call the run
identities signed since then, with its transaction hash (see
[FRICTION-LOG.md](FRICTION-LOG.md) #5).

### Keeping the testnet deploy alive

Testnet archives contracts whose time to live runs out, and the contracts' own
`extend_ttl` renews to about 30 days at most (the vault and the distributor only
when less than a day is left). One script shows
how long every instance, the two token SACs and each WASM still live, and renews
them to the network maximum (about 180 days). Any funded identity can pay:

```bash
node scripts/ttl.mjs                                      # show
node scripts/ttl.mjs --extend --source <funded identity>  # renew
```

Both recorded deploys (staged and one graph) were renewed on 2026-12-10, every entry
to about 180 days. The script does not touch the
per-period and per-investor entries (see [Known limits](#known-limits)); an
entry already archived needs `stellar contract restore` first.

**Keys.** Signing stays with the Stellar CLI identities (`rcl-admin`,
`rcl-trustee`, `rcl-borrower`, `rcl-inv1`, `rcl-inv2`, `rcl-treasury`) in the
CLI's own store. The repository holds public addresses only
([deploy/testnet.json](deploy/testnet.json)); there is no `.env`.

## Trust model

The vault enforces the order of events and who may trigger each one. It does
**not** guarantee that holders are paid: the admin is trusted for that.

| Role | Can | Cannot |
|---|---|---|
| Admin (vault) | set the terms once; pay each coupon either pro rata to token balances (`pay_coupon_pro_rata`: the vault computes each share from the holders the admin lists) or to **any addresses in any split** that adds up to the coupon (`pay_coupon`), plus a fee to any address of up to 70% of the batch; send the principal to settlement; **replace the vault's code** | with the current code, pay a coupon before it is due or twice; on the pro-rata path, pay a holder anything but its share, or leave out any token (an upgrade removes every limit) |
| Trustee | release the raise (only to the borrower), extend grace, declare default on an unpaid period, send what is left to settlement; after declaring default, never send it, which leaves the money in the vault | send money anywhere but the borrower or settlement |
| Settlement admin | choose who `settle_batch` pays and how much (it burns their tokens); **`withdraw` the money to any address**; before the first settlement, **`refund` it back into the vault, where only an upgrade can move it**; after either, `mark_settled` still marks a Matured vault Settled; pause (blocks `mature`, `recover` and every payout); replace its code | |
| Sale admin | **replace the sale's code**, including while it holds the raise; freeze a buyer, which blocks their refund and token claim; take the security tokens out of the sale before it closes, leaving buyers unable to claim | |
| Borrower | pay in for a period | take anything back |

There is no pause on the vault and no way to change its admin or trustee. The
distributor admin can pause and upgrade it; a paused distributor stops coupons,
and therefore maturity. The security token's issuer can claw back any holder's
tokens, and `settle_batch` refuses to pay an address with none. In the testnet
deploy all of these admins, and the issuer, are one key.

## Composability risks

| Risk | What happens here | What limits it |
|---|---|---|
| **Dependency upgrades** | All four contracts can be upgraded in place by their admin (`upgrade` in each). The vault keeps the sale, distributor and settlement addresses it got in its constructor and has no way to change them. An upgrade keeps the address, so the vault keeps calling it; if new code changes `distribute`, `deposit` or `get_raise`, or the transfers they make, the vault's calls fail and only an upgrade of the vault can follow. | Upgrades are in-place, so no link breaks by address. After an upgrade, `ctg smoke` re-checks the addresses each vault links to and that `get_raise` still answers; a changed `distribute` or `deposit` shows up only in [integration/tests/lifecycle.rs](integration/tests/lifecycle.rs). The vault's own upgrade was exercised on testnet (v1 → v2 → v1, same address, storage intact: [docs/upgrade-run.md](docs/upgrade-run.md)). `ctg doctor` flags a vault whose deployed WASM differs from source. |
| **One shared distributor** | Every offering pays coupons through the same `yield_distributor`. | Its pause or upgrade reaches every vault at once; stated in the [Trust model](#trust-model). |
| **Reentrancy** | The vault calls the sale, the distributor, the settlement and the USDC contract. | The Soroban host blocks reentrant calls, direct or indirect ([Stellar smart-contract security guide](https://github.com/stellar/stellar-dev-skill/blob/40801dbb526ba3f53faa5fc73daef5efc9ce9f9e/skills/smart-contracts/security.md#what-the-platform-rules-out)). The vault also writes its state before every external call (checks-effects-interactions: `disburse`, `pay_coupon`, `pay_coupon_pro_rata`, `mature`, `recover`), so a failed call reverts the whole transaction with no half-written state. |
| **Cross-contract authorization** | The distributor and the settlement move USDC out of the vault one call below the vault's own. | The vault pre-authorizes exactly those transfers, per recipient and amount, with `authorize_as_current_contract`: only those exact transfers (same recipient, same amount) can be made in that call. Two negative tests put a rogue distributor behind the vault, one that sends the coupon to a thief and one that pays each holder twice, and both calls are refused with only the admin signing (`a_distributor_that_redirects_the_coupon_is_refused`, `a_distributor_that_pays_more_than_listed_is_refused`); with authorization forced open the same calls go through, so the refusal comes from the pre-authorization. An admin upgrade of the vault can change it. Other tests: `pay_coupon_with_only_the_admin_signing` (the admin signs only the vault call, and the distributor's transfers still go through), `only_the_borrower_pays_in_and_must_sign_the_vault_call` (a signature on the USDC transfer alone is refused), `only_the_admin_pays_a_coupon`, `only_the_admin_pays_a_pro_rata_coupon`, `only_the_admin_matures`, `only_the_trustee_recovers`, and the four-contract test [integration/tests/lifecycle.rs](integration/tests/lifecycle.rs). |
| **Trust in the admins** | Upgrades, payout splits and `withdraw` are admin powers. | Deliberate for a security token (freeze, clawback, upgrade when rules change); every power is listed in the [Trust model](#trust-model). |

## Known limits

Found in an independent review, plus the limits of the v3 pro-rata path. None is fixed in the recorded contracts.

| Limit | Effect |
|---|---|
| A zero coupon is accepted by `configure`, but the distributor refuses a zero amount | no coupon can be paid, so no maturity; if the borrower repaid the principal there is no default either. Only an upgrade frees the money |
| The coupon fee comes out of the vault balance | with no extra balance, the fee eats into the principal: `mature` fails and default cannot be declared unless the borrower pays extra |
| The distributor takes at most 30 recipients and the vault pays a period in one call | an offering with more than 30 holders cannot pay a coupon (the error shows as `AlreadyConfigured`, the code of the distributor's `BatchTooLarge`) |
| `pay_coupon_pro_rata` needs the listed balances to add up to `principal` exactly | it assumes one token per stroop of principal (the sale's 1:1 price) and a token used by this offering only; tokens still unclaimed in the sale, burned, or of the same asset from another offering make it refuse (`HoldersMismatch`), and the admin falls back to `pay_coupon` |
| `pay_coupon_pro_rata` reads a balance for every listed address | a listed account with no trustline for the token fails the whole call (the token contract's error `#13`, seen in simulation on testnet); a holder with a trustline and zero balance is skipped |
| `pay_coupon_pro_rata` rounds each share down | the remainder, under one stroop per holder per period, stays in the vault; after maturity only an upgrade moves it (as the next row) |
| `mature` can send less than the vault holds | the rest stays in the vault: only an upgrade can move it after Matured, Settled or Recovered |
| `mark_settled` needs a settlement balance of exactly zero | anyone can block it by sending 1 stroop, until the settlement admin withdraws it |
| Only `disburse` leaves Funded | if the trustee never acts, investors have no refund |
| Default looks only at what was paid in for that period | paying everything into period 0 still allows default on period 1 |
| After a full release, a default finds the vault empty | what protects the holders is the loan's collateral, enforced off-chain. Its proceeds can be sent to the vault (a plain USDC transfer; `pay_in` needs the borrower), and `recover` sends the whole vault balance to settlement for a pro-rata payout (test `recover_sends_everything_to_settlement`, with a `pay_in` after default). A transfer from someone other than the borrower is not exercised by any test or testnet run |

Also:

- `PaidIn` and `Distributed` per period live in persistent storage and get only
  the network's minimum TTL when written (about 7 days on testnet): the
  contract's bump fires only below one day left, and `extend_ttl` bumps only the
  instance. A loan with periods months apart needs those entries extended (or
  restored) before maturity.
- After `declare_default`, `recover` needs a balance in the vault. A default
  with the vault already empty stays in Defaulted with nothing to recover.
- Offering C reuses `settlement_a`: it exists only for the upgrade demo and
  never reaches settlement.

## Repository

```
contracts/          token_sale, yield_distributor, maturity_settlement (imported), repayment_vault (new)
integration/        the four contracts as WASM in one test: full cycle and default path
caatinga.config.ts  the graph, wiring and smoke reads
deploy/             public testnet addresses, ledger schedule, saved v1/v2/v3 vault WASM
scripts/            setup, schedule, lifecycle, upgrade demo, hashes, TTL, CI
docs/               testnet runs with hashes, first and final ctg doctor, metrics, terminal recording
FRICTION-LOG.md     what slowed us down in Caatinga, and how we got past it
```

## License

Apache-2.0, see [LICENSE](LICENSE) and [NOTICE](NOTICE).
