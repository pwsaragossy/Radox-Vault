# Testnet run, offering E: offering D with the first guarantee tried while money waits

Run of 2026-12-09 (UTC) for the demo video. Offering E repeats offering D (same amounts, same split, same coupons, same
order) with one change: the trustee's attempt to release the money before the raise closes is made after investor one
has paid, while that money waits in the sale, and before investor two pays. In offering D the same attempt was made
before any investor paid. Offering E has its own sale, settlement, vault and security token (RCLE), deployed by
`ctg deploy vault_e` (Caatinga 3.14.0) next to offerings A to D, which were not touched. Testnet build
(`--features testnet`): the vault and settlement accept only Circle's testnet USDC
(`CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA`). The investors paid with the USDC offering D returned to
them; the company's two coupons came from one friendbot account (`rcl-fund-7`) through the testnet DEX.

Reproduce:

```
node scripts/offering-e.mjs setup 100000
WITH_OFFERING_E=1 npx ctg deploy vault_e --source rcl-admin --network testnet --no-wire
node scripts/offering-e.mjs run
node scripts/testnet-hashes.mjs <ISO start>
```

The run log below is what the script printed; the hashes come from Horizon.

## Run 2026-12-09T07:14:36.431Z

Offering E: 100,000 USDC raised (inv1 60%, inv2 40%), coupon 5,000 USDC per period, due ledgers 6155507, 6155567, grace 12.
sale_e `CBCAEJMKWZ2AVA6QF77CERBRUHJZGXSZH3JUH73OE5DT7HLBBHTSMIJZ` · vault_e `CDXIJCLHEU6RDLO7AR6Q6W67TMYVLB5JYHZB4Y72ZETFSKZIVQ222VF4` · settlement_e `CBROCOYTXJHNL2O65YAG627FEHT7FX6WZV7Y2SX7PUOJZ2CIUDZB6G6Y` · distributor `CACS5FD2FNS35O4G6SSXJXZI2CHLXUMXTPTSKHXSVKQLSANQVQTEWQAR` · RCLE SAC `CA5EW5HUDKTBJGBKGJ2OYPWNKPDXSN43M6FN753KZQM26CIQFWON3VJC`

| step | signer | call | result |
|---|---|---|---|
| 0 wire | admin | `initialize` | null |
| 0 wire | admin | `create` | null |
| 0 wire | admin | `configure` | null |
| 1 investors buy | admin | `mint` | ok |
| 1 investors buy | admin | `set_active` | ok |
| 1 investors buy | inv1 | `trade` | null |
| money waiting | admin | `get_raise` (read) | [1,0,"1000000000000","600000000000"] |
| guarantee: no release before the target closes | trustee | `disburse` | **refused** `Error(Contract, #3)` (simulation, no transaction) |
| 1 investors buy | inv2 | `trade` | null |
| 2 sale closes | admin | `close` | null |
| 2 sale closes | inv1 | `claim_tokens` | null |
| 2 sale closes | inv2 | `claim_tokens` | null |
| 2 raise lands in vault | admin | `sync_raise` | 1 |
| guarantee: only the trustee releases | borrower | `disburse` | **refused** `refused` (simulation, no transaction) |
| 3 trustee releases | trustee | `disburse` | null |
| 4 company pays in | borrower | `pay_in` | null |
| 5 coupon 1 of 2 | admin | `pay_coupon` | null |
| 4 company pays in | borrower | `pay_in` | null |
| 5 coupon 2 of 2 | admin | `pay_coupon` | null |
| 6 mature | admin | `mature` | null |
| 6 settle | admin | `settle_batch` | null |
| 6 settled | admin | `mark_settled` | null |

Final: vault_e state 5 (5 = Settled).

## Every signed transaction, in order (Horizon)

All 23 successful. The first `deploy` (07:13:20) is the RCLE asset contract, made by `setup`; the next three are sale_e, settlement_e and vault_e, made by `ctg deploy`. The two refused calls are not here: they were refused in simulation, so no transaction exists.

| time (UTC) | signer | contract | function | tx |
|---|---|---|---|---|
| 07:13:20 | admin | - | `deploy` | [ef54bd471294…](https://stellar.expert/explorer/testnet/tx/ef54bd471294965c4351e262c20ccd0558c33f8544d136dcf1a7cf0ed3251671) |
| 07:14:10 | admin | - | `deploy` | [5558f34d1ca3…](https://stellar.expert/explorer/testnet/tx/5558f34d1ca31efa9e7d6bf081554aff3baf651d06fa1bfa48bc45ec2820c871) |
| 07:14:15 | admin | - | `deploy` | [3638f64d0bb6…](https://stellar.expert/explorer/testnet/tx/3638f64d0bb6980a8db383c51ee28eb7d88845e3cb4cfab7be4a223b24dd0e3b) |
| 07:14:20 | admin | - | `deploy` | [d17c848a992b…](https://stellar.expert/explorer/testnet/tx/d17c848a992b38efe200c817b4c6a8133e0f53648909e1edd73bacbd14ac6470) |
| 07:14:40 | admin | settlement_e | `initialize` | [15629ec46e09…](https://stellar.expert/explorer/testnet/tx/15629ec46e09e0abc30795be980868602fe8f6136b3c160ef6a383aa6526b93f) |
| 07:14:45 | admin | sale_e | `create` | [e0efcabd5852…](https://stellar.expert/explorer/testnet/tx/e0efcabd585271504d32f376f5a1dd1e90d63667d9c69cf9d0de108627e273e7) |
| 07:14:50 | admin | vault_e | `configure` | [75ed494db8fb…](https://stellar.expert/explorer/testnet/tx/75ed494db8fb44c42fb3b481d4382dce8f6f9bdfbeccd904c5d4e453eb165145) |
| 07:14:55 | admin | RCLE SAC | `mint` | [a419e65c01e6…](https://stellar.expert/explorer/testnet/tx/a419e65c01e6063b9d225316345427704421732d7ed719f9395c8bacd35e3f65) |
| 07:15:00 | admin | sale_e | `set_active` | [08c576178277…](https://stellar.expert/explorer/testnet/tx/08c576178277d37adfa4ef16ad1682661c918ba6ca77ec13850787ff5c69f762) |
| 07:15:10 | inv1 | sale_e | `trade` | [41486665602f…](https://stellar.expert/explorer/testnet/tx/41486665602ff79f526c12fabc288522617e1beb2a78a9494d6941bd972d8a42) |
| 07:15:15 | inv2 | sale_e | `trade` | [6e5f7ac3ecc1…](https://stellar.expert/explorer/testnet/tx/6e5f7ac3ecc19371a48acd26a379b49ed2b689604f47cadda8cfa819dd6f74d4) |
| 07:15:20 | admin | sale_e | `close` | [e8df95ae27c8…](https://stellar.expert/explorer/testnet/tx/e8df95ae27c81990709c021c51550178de12a181f4db77e470fbaef53eaa7c0b) |
| 07:15:25 | inv1 | sale_e | `claim_tokens` | [7ebadd883f67…](https://stellar.expert/explorer/testnet/tx/7ebadd883f674dba92e786ae739d8e4b72564e24b3a7789f1a629ce846eeb832) |
| 07:15:30 | inv2 | sale_e | `claim_tokens` | [b844f67780b4…](https://stellar.expert/explorer/testnet/tx/b844f67780b494abf7dacb60adb232338da30bad7fa4c138907b2c2f4957e2c5) |
| 07:15:35 | admin | vault_e | `sync_raise` | [29ae2896c5cd…](https://stellar.expert/explorer/testnet/tx/29ae2896c5cdfdaa68fc23fb27c6cb25186108cefc754e730bf02df8a45b8097) |
| 07:15:40 | trustee | vault_e | `disburse` | [546db69a7af2…](https://stellar.expert/explorer/testnet/tx/546db69a7af2c10ad3822d038473bd3d1e20e8bd0cf90894a1a15fc5ede408f5) |
| 07:15:45 | borrower | vault_e | `pay_in` | [1a32265c1137…](https://stellar.expert/explorer/testnet/tx/1a32265c11376ea3324ccf3fb74b6677c85c71cd83aa40ef913d1effc6565874) |
| 07:26:35 | admin | vault_e | `pay_coupon` | [ef5e9525955d…](https://stellar.expert/explorer/testnet/tx/ef5e9525955d3f4d9cd6f8e2d24e5cb077e8e5e7d693e50a88684065887e4312) |
| 07:26:40 | borrower | vault_e | `pay_in` | [750d4c774d74…](https://stellar.expert/explorer/testnet/tx/750d4c774d740f268e0a7a09d34921a2eff61895e0a61bf228f4233134752f2e) |
| 07:31:30 | admin | vault_e | `pay_coupon` | [16d627379aa5…](https://stellar.expert/explorer/testnet/tx/16d627379aa567bd5f595606ca3d7a17328a988980e1374cfc7e4a46333fcba6) |
| 07:31:35 | admin | vault_e | `mature` | [96aa19f929b4…](https://stellar.expert/explorer/testnet/tx/96aa19f929b4ccafcac6db48ea703640330dff1e519c5e187189b5dff4cf79c4) |
| 07:31:40 | admin | settlement_e | `settle_batch` | [d0259ef5a12c…](https://stellar.expert/explorer/testnet/tx/d0259ef5a12c31d92857d8acfe980c0eebe75653a37bb123a0db7102afaa2337) |
| 07:31:45 | admin | vault_e | `mark_settled` | [2be9954606bc…](https://stellar.expert/explorer/testnet/tx/2be9954606bc91e4a7023286491dc1150d03ddb7109096e9b8fa9418329e8ce3) |

## What changed from offering D

| | offering D (2026-12-08) | offering E (2026-12-09) |
|---|---|---|
| trustee's early release attempt | after `configure`, before any money (19:52:24-29) | after inv1's `trade` (07:15:10), with 60,000 USDC waiting in sale_e, before inv2's `trade` (07:15:15) |
| sale_e `get_raise` at that moment | not read | `[1, 0, 1000000000000, 600000000000]`: escrow mode, target 100,000, raised 60,000 (7 decimals) |
| refusal | `Error(Contract, #3)` WrongState | same: `Error(Contract, #3)` WrongState |
| everything else | | same calls, same amounts, same order |

## Balances after the run (Horizon, 2026-12-09 ~07:32 UTC)

The investors started this run with the USDC offering D returned to them (inv1 66,000, inv2 44,000).

- inv1: RCLE 0, USDC 72,000 (paid 60,000; got 3,000 + 3,000 coupons and 60,000 principal: +6,000)
- inv2: RCLE 0, USDC 48,000 (paid 40,000; got 2,000 + 2,000 and 40,000: +4,000)
- borrower (the company): USDC 0 (had 10,000 for the coupons; received 100,000; paid in 5,000 + 105,000)
- Every RCLE token was burned by clawback in `settle_batch`. Final vault_e state 5, Settled.
