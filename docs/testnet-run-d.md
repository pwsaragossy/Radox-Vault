# Testnet run, offering D: the full cycle at 100,000 USDC

Run of 2026-12-08 (UTC) for the demo video. Offering D has its own sale, settlement, vault and security token (RCLD),
deployed by `ctg deploy vault_d` (Caatinga 3.14.0) next to offerings A, B and C, which were not touched. Testnet build
(`--features testnet`): the vault and settlement accept only Circle's testnet USDC
(`CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA`), bought on the testnet DEX with XLM from six friendbot
accounts (`rcl-fund-1..6`) that paid straight to the investors and the company. vault_d runs the current source,
v2 (`cf61a8398fbb87e5…`, the same WASM as `deploy/wasm/repayment_vault_v2.wasm`); sale_d and settlement_d run the same
WASM as offering A.

Reproduce:

```
node scripts/offering-d.mjs setup 100000
WITH_OFFERING_D=1 npx ctg deploy vault_d --source rcl-admin --network testnet --no-wire
node scripts/offering-d.mjs run
node scripts/testnet-hashes.mjs <ISO start>
```

The run log below is what the script printed; the hashes come from Horizon.

## Run 2026-12-08T19:52:10.488Z

Offering D: 100,000 USDC raised (inv1 60%, inv2 40%), coupon 5,000 USDC per period, due ledgers 6147320, 6147380, grace 12.
sale_d `CAIGHFZMLAOYJZM5O4R67QB3AV4QZEZCTPRTJXN7SRRNX5EHYJLOUT5E` · vault_d `CBBFY5ZLBJCHVF2V6OV3PYPRP2NKS6OBYJKAC5ZGYPT4DKVCFZCOVUQA` · settlement_d `CDO3P7BHT5JVA7PITDXEH52TNXTC6DIZ7ZPN5N2LP5XZ4QBZCI4MH6JJ` · distributor `CACS5FD2FNS35O4G6SSXJXZI2CHLXUMXTPTSKHXSVKQLSANQVQTEWQAR` · RCLD SAC `CB4RK5IDPHJ663OX2KTS3YIK4YZOT3F6C3GDJUAHXWML6V3OWVPPIOAL`

| step | signer | call | result |
|---|---|---|---|
| 0 wire | admin | `initialize` | null |
| 0 wire | admin | `create` | null |
| 0 wire | admin | `configure` | null |
| guarantee: no release before the target closes | trustee | `disburse` | **refused** `Error(Contract, #3)` (simulation, no transaction) |
| 1 investors buy | admin | `mint` | ok |
| 1 investors buy | admin | `set_active` | ok |
| 1 investors buy | inv1 | `trade` | null |
| 1 investors buy | inv2 | `trade` | null |
| 2 sale closes | admin | `close` | null |
| 2 sale closes | inv1 | `claim_tokens` | null |
| 2 sale closes | inv2 | `claim_tokens` | null |
| 2 raise lands in vault | admin | `sync_raise` | 1 |
| guarantee: only the trustee releases | borrower | `disburse` | **refused** before submit: the call needs the trustee's signature (`cfg.trustee.require_auth()`, `contracts/repayment_vault/src/lib.rs:321`), which the borrower cannot give; no transaction |
| 3 trustee releases | trustee | `disburse` | null |
| 4 company pays in | borrower | `pay_in` | null |
| 5 coupon 1 of 2 | admin | `pay_coupon` | null |
| 4 company pays in | borrower | `pay_in` | null |
| 5 coupon 2 of 2 | admin | `pay_coupon` | null |
| 6 mature | admin | `mature` | null |
| 6 settle | admin | `settle_batch` | null |
| 6 settled | admin | `mark_settled` | null |

Final: vault_d state 5 (5 = Settled).

## Every signed transaction, in order (Horizon)

All 22 successful. Deploys and wire included.

| time (UTC) | signer | contract | function | tx |
|---|---|---|---|---|
| 19:51:49 | admin | - | `deploy` | [157c15a33828…](https://stellar.expert/explorer/testnet/tx/157c15a338287f670e2cb3a2df600bd81b2cbcd48f39943ad9377d0f8bcf3518) |
| 19:51:54 | admin | - | `deploy` | [d6a15c8f9888…](https://stellar.expert/explorer/testnet/tx/d6a15c8f988813f74c6f6755f25e5f33cc4694cc59ccc3966c80578ce8641dac) |
| 19:51:59 | admin | - | `deploy` | [06acd4555c05…](https://stellar.expert/explorer/testnet/tx/06acd4555c0554b522d70fe8ebccb80938aa82c7153e2d097330bc02be2ae8b0) |
| 19:52:14 | admin | settlement_d | `initialize` | [ca6c5fde3271…](https://stellar.expert/explorer/testnet/tx/ca6c5fde3271049eb50e113ce4d992f8496640f0df665a64a75ffe80ae6a1680) |
| 19:52:19 | admin | sale_d | `create` | [4381c9c162d5…](https://stellar.expert/explorer/testnet/tx/4381c9c162d54bb3371f3aa2e9be1593eb9298aacd9b2e23d8106d1931aef16c) |
| 19:52:24 | admin | vault_d | `configure` | [66c14f4fcfe9…](https://stellar.expert/explorer/testnet/tx/66c14f4fcfe9a0420af25bf90552278867aa56f7b7c1fd6f939bbc768532b73f) |
| 19:52:29 | admin | RCLD SAC | `mint` | [3ef6d2991b38…](https://stellar.expert/explorer/testnet/tx/3ef6d2991b38e8f86fb2347d2c08b23cf896eb84836bf8c773eeab23af5b4bf5) |
| 19:52:34 | admin | sale_d | `set_active` | [912efa3ead18…](https://stellar.expert/explorer/testnet/tx/912efa3ead1841fa47e7b015549189a24f509d89284a387b71b93ad5d07f3387) |
| 19:52:39 | inv1 | sale_d | `trade` | [ffd03ec44dfc…](https://stellar.expert/explorer/testnet/tx/ffd03ec44dfc2c1c0eda14ab43f51379f3e236383fa37273543eb8f2052c34a5) |
| 19:52:44 | inv2 | sale_d | `trade` | [096666dd483d…](https://stellar.expert/explorer/testnet/tx/096666dd483d03a609526ac0a4d813689875dcead995d3fb75c446c0ac79b50c) |
| 19:52:49 | admin | sale_d | `close` | [37585a8ec16d…](https://stellar.expert/explorer/testnet/tx/37585a8ec16df0e52a35519cbab99c93317f5faf5f79a72e73459e64401346bd) |
| 19:52:54 | inv1 | sale_d | `claim_tokens` | [72d1b89336ee…](https://stellar.expert/explorer/testnet/tx/72d1b89336eeda94582a7ba99644d4ec7714233debc327f5d825e85d976bf4c1) |
| 19:52:59 | inv2 | sale_d | `claim_tokens` | [e42ec73dd182…](https://stellar.expert/explorer/testnet/tx/e42ec73dd1826d745f30f3a48e3c507ee69cd3910864ddd0fb51872b39db0e03) |
| 19:53:04 | admin | vault_d | `sync_raise` | [6b36754dde41…](https://stellar.expert/explorer/testnet/tx/6b36754dde4149019d6671999b4967a435802767985ad281d88b68d693bcff25) |
| 19:53:14 | trustee | vault_d | `disburse` | [45223fc5ace6…](https://stellar.expert/explorer/testnet/tx/45223fc5ace60a4777645eb3c0a896f98b8a28ad31ca8fd130f3156f06591119) |
| 19:53:19 | borrower | vault_d | `pay_in` | [ee7b0a27af68…](https://stellar.expert/explorer/testnet/tx/ee7b0a27af683c269e77f07defdc0eaf93982aef9a2c84885ac60449ed9e1895) |
| 20:04:19 | admin | vault_d | `pay_coupon` | [2e35645b6fe0…](https://stellar.expert/explorer/testnet/tx/2e35645b6fe00eb2d3e1ab6152fa1e2d8339b5d1040463d49af42b9462706f2b) |
| 20:04:24 | borrower | vault_d | `pay_in` | [e5066f64f8c1…](https://stellar.expert/explorer/testnet/tx/e5066f64f8c10c1441f440bdcf97ccfceb4232c1753f65fc79e91dc3cd83a4fa) |
| 20:09:14 | admin | vault_d | `pay_coupon` | [f5b7c6f155fa…](https://stellar.expert/explorer/testnet/tx/f5b7c6f155fa69c57aa1221afe1e4603b8e62804d72ba00ad68133f776bf82a4) |
| 20:09:19 | admin | vault_d | `mature` | [d702e66e51d8…](https://stellar.expert/explorer/testnet/tx/d702e66e51d805e0c7abe19e66537ad46296b2973d165bf74c1dbd266b8a0b72) |
| 20:09:24 | admin | settlement_d | `settle_batch` | [9e0d82404f58…](https://stellar.expert/explorer/testnet/tx/9e0d82404f5896e938141891249a9ead23c0f95e83241ac57b9e15cf3f036b2a) |
| 20:09:29 | admin | vault_d | `mark_settled` | [f6be9c1692ad…](https://stellar.expert/explorer/testnet/tx/f6be9c1692adb0384f7c99e1af2cf4db0e6fb72be063b3c0cd4e0c50e5888f26) |

## Balances after the run (Horizon, 2026-12-08 ~20:12 UTC)

- inv1: RCLD 0, USDC 66,000 (paid 60,000; got 3,000 + 3,000 coupons and 60,000 principal)
- inv2: RCLD 0, USDC 44,000 (paid 40,000; got 2,000 + 2,000 and 40,000)
- borrower (the company): USDC 0 (had 10,000 for the coupons; received 100,000; paid in 5,000 + 105,000)
- Every RCLD token was burned by clawback in `settle_batch`. Final vault_d state 5, Settled.
