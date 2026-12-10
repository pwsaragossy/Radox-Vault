# Testnet run: both paths, end to end

Run of 2026-12-06 (UTC) on Stellar testnet, against the seven contracts `ctg deploy` published and `ctg wire` configured in one pass (`caatinga.config.ts`). Reproduce with:

```
node scripts/setup-testnet.mjs        # identities, issuer flags, SACs, trustlines, DEX USDC
node scripts/schedule.mjs 150 210 12  # due ledgers for both offerings
npx ctg build && npx ctg deploy --network testnet --source rcl-admin
npx ctg smoke --network testnet
node scripts/lifecycle.mjs            # both paths, waits for the due ledgers
node scripts/testnet-hashes.mjs <ISO start time>
```

Schedule: due ledgers 6104245 and 6104305, grace 12 ledgers. Each offering raises 10 USDC (inv1 6, inv2 4), coupon 0.5 USDC per period.

## Contracts (from caatinga.artifacts.json)

| name | contract ID | wasm hash |
|---|---|---|
| distributor | [CACS5FD2FNS35O4G6SSXJXZI2CHLXUMXTPTSKHXSVKQLSANQVQTEWQAR](https://stellar.expert/explorer/testnet/contract/CACS5FD2FNS35O4G6SSXJXZI2CHLXUMXTPTSKHXSVKQLSANQVQTEWQAR) | `8b2be82d6c63783c…` |
| sale_a | [CAXAM6ACCIE5JW4QYHHJJTYMAQQM4YTGNHBSMEQDT3LCH4O2REDM4Y3V](https://stellar.expert/explorer/testnet/contract/CAXAM6ACCIE5JW4QYHHJJTYMAQQM4YTGNHBSMEQDT3LCH4O2REDM4Y3V) | `5de7d4438e6a45f1…` |
| settlement_a | [CA7LCKH63J6VGM7TBJOPLRIE4DBJ4EZNSGOHJPJBCEOGJEDRMJ7QAQBX](https://stellar.expert/explorer/testnet/contract/CA7LCKH63J6VGM7TBJOPLRIE4DBJ4EZNSGOHJPJBCEOGJEDRMJ7QAQBX) | `40644ca478beedc5…` |
| vault_a | [CAOQM5GI6P4L6RS7WCE76EYYU37B644VYL7673AYMBDBBVQCRCF4DIC6](https://stellar.expert/explorer/testnet/contract/CAOQM5GI6P4L6RS7WCE76EYYU37B644VYL7673AYMBDBBVQCRCF4DIC6) | `00083fcf4acdf121…` |
| sale_b | [CDJDCKLDAWMJZRCT5LKCSBZ6MBNUYWV5WVY3IVYKH25TAB5JB6EMYLTB](https://stellar.expert/explorer/testnet/contract/CDJDCKLDAWMJZRCT5LKCSBZ6MBNUYWV5WVY3IVYKH25TAB5JB6EMYLTB) | `5de7d4438e6a45f1…` |
| settlement_b | [CAICERNFKRJJOCLZ5DHFA26KE3I74N3VRFOJY7S2CQVZ2UNJYXJFTBRP](https://stellar.expert/explorer/testnet/contract/CAICERNFKRJJOCLZ5DHFA26KE3I74N3VRFOJY7S2CQVZ2UNJYXJFTBRP) | `40644ca478beedc5…` |
| vault_b | [CB2NFYD23OMHJ47VLMA7B5BBJK2Q2WJP3XR4FTDBA3FPKGZX6YIPHC3U](https://stellar.expert/explorer/testnet/contract/CB2NFYD23OMHJ47VLMA7B5BBJK2Q2WJP3XR4FTDBA3FPKGZX6YIPHC3U) | `00083fcf4acdf121…` |

Smoke after wire, at the time of this run: `ctg smoke` 8/8 reads (state, version, config, links on both vaults). The smoke had 24 reads from the CI stage (offerings A–C); today it has 18 on a fresh deploy and 40 on the recorded one (README).

## Every signed call, in order

Offering A (vault_a): raise, disburse, coupon 0, coupon 1 with principal, mature, settle_batch, mark_settled. Final state 5, Settled.
Offering B (vault_b): raise, disburse 9 of 10, no payment, declare_default after due + grace, recover the 1 USDC reserve, settle_batch pro rata. Final state 7, Recovered.

| time (UTC) | signer | contract | function | tx |
|---|---|---|---|---|
| 08:04:28 | admin | RCLA SAC | `mint` | [ab5fc4b4f284…](https://stellar.expert/explorer/testnet/tx/ab5fc4b4f28483102764f7a1c27d1be52487bd4ec6a3af7dbd4aed8233f01672) |
| 08:04:33 | admin | sale_a | `set_active` | [936d4e64b44b…](https://stellar.expert/explorer/testnet/tx/936d4e64b44b98e5be5465bd948cf3023106f70573c0fc8eb04ef3431985632e) |
| 08:04:38 | inv1 | sale_a | `trade` | [084f7347a77e…](https://stellar.expert/explorer/testnet/tx/084f7347a77e3afde4a3e6676e67b2cf259e9ea6d87243322db02beb6baf3849) |
| 08:04:43 | inv2 | sale_a | `trade` | [77ad60f91486…](https://stellar.expert/explorer/testnet/tx/77ad60f91486aafca3c9a9f9a5021d7bfd6de89491c67ff7dc16059995711798) |
| 08:04:48 | admin | sale_a | `close` | [bf669b10548e…](https://stellar.expert/explorer/testnet/tx/bf669b10548ecb5be369b77e370fcc80a301086bf204e49522f0feed2dd6199a) |
| 08:04:53 | inv1 | sale_a | `claim_tokens` | [0812e852d734…](https://stellar.expert/explorer/testnet/tx/0812e852d734972b7622efcf31f36c782a125771746db51ce9f875bf620fd464) |
| 08:04:58 | inv2 | sale_a | `claim_tokens` | [4d92bb132878…](https://stellar.expert/explorer/testnet/tx/4d92bb132878d251a2f10077c5ab9ad393404c0b4ffb1edd9f896f65c3be2752) |
| 08:05:03 | admin | vault_a | `sync_raise` | [c2189ccf74b7…](https://stellar.expert/explorer/testnet/tx/c2189ccf74b7decc243185322e06843ee8374abfeea9c57e499173e15ca7d47e) |
| 08:05:08 | admin | RCLB SAC | `mint` | [b230226e78d1…](https://stellar.expert/explorer/testnet/tx/b230226e78d16ff0a9e83d5bc5f347487fd48bbcff091d9bb61f20d07ced74e2) |
| 08:05:13 | admin | sale_b | `set_active` | [2eebfd9edb76…](https://stellar.expert/explorer/testnet/tx/2eebfd9edb768dfea03cd47acafb49b1a8643a4b8d80ac8194649b89b49f95c4) |
| 08:05:18 | inv1 | sale_b | `trade` | [2ff93234bbc2…](https://stellar.expert/explorer/testnet/tx/2ff93234bbc20206caf065fb035d3d778383a50f82d086f1134c9bb1dbf69142) |
| 08:05:23 | inv2 | sale_b | `trade` | [a1a0b4174a65…](https://stellar.expert/explorer/testnet/tx/a1a0b4174a65c45323ef0df0b293dbdcf27cebfbaac530381c0c4ee027c3c204) |
| 08:05:28 | admin | sale_b | `close` | [5bb25382304f…](https://stellar.expert/explorer/testnet/tx/5bb25382304f848391dcc70bc8168ec87ad003076d252c051d5412a8e2d8ea81) |
| 08:05:33 | inv1 | sale_b | `claim_tokens` | [e0f32b49ac10…](https://stellar.expert/explorer/testnet/tx/e0f32b49ac10f4de21a25e36fda8892d0ef8a14f7a37aa0534449a6dc0fa0485) |
| 08:05:38 | inv2 | sale_b | `claim_tokens` | [233ca2959405…](https://stellar.expert/explorer/testnet/tx/233ca29594055f9421266ed9c7be01cf08c7d47d9e3353803e695436595345aa) |
| 08:05:43 | admin | vault_b | `sync_raise` | [bdd9ea101bae…](https://stellar.expert/explorer/testnet/tx/bdd9ea101baecb3093b3b01ff5a2b5ac0ca1f328c8f72e560aefa2b29ea8be38) |
| 08:05:48 | trustee | vault_a | `disburse` | [50f9fb7e5e1c…](https://stellar.expert/explorer/testnet/tx/50f9fb7e5e1cf483f15ad0204134ca0e4e41995d78f25880ccb25f64bad37e09) |
| 08:05:53 | trustee | vault_b | `disburse` | [de3a5e9e07ed…](https://stellar.expert/explorer/testnet/tx/de3a5e9e07ed1f3472444b95b5d877412cacd67266ee155c5fcd8ddafbf24bb5) |
| 08:05:58 | borrower | vault_a | `pay_in` | [f54029cb4c58…](https://stellar.expert/explorer/testnet/tx/f54029cb4c58aab4a1c7a818913d0cc917b918b29e3644b05043d9bca9195017) |
| 08:14:38 | admin | vault_a | `pay_coupon` | [c6334274934a…](https://stellar.expert/explorer/testnet/tx/c6334274934a3aba20d43082be9eaf13b23f077533611eb3e935793d501cb746) |
| 08:14:43 | borrower | vault_a | `pay_in` | [13d2677160ad…](https://stellar.expert/explorer/testnet/tx/13d2677160ada5687e901c3ef4e3d4580a2f5443a0ff199a2f5af9362c973bb5) |
| 08:15:43 | trustee | vault_b | `declare_default` | [734ad16d0224…](https://stellar.expert/explorer/testnet/tx/734ad16d0224de6b02eb82c36e1d279e2ad917f02d7ad6833339ae71fbd74b4b) |
| 08:15:48 | trustee | vault_b | `recover` | [68b2b3cc13bb…](https://stellar.expert/explorer/testnet/tx/68b2b3cc13bb95e61104c623f6b0aad3d166de5b06ae7ae434baee0bb652ab56) |
| 08:15:53 | admin | settlement_b | `settle_batch` | [135e29dbb15d…](https://stellar.expert/explorer/testnet/tx/135e29dbb15d059317cff0edac2780ac3ab471ef9645cf3a2534594d7da9f14e) |
| 08:19:43 | admin | vault_a | `pay_coupon` | [757fd6a54c79…](https://stellar.expert/explorer/testnet/tx/757fd6a54c79ee8325b58239e3c5a59e4f544d8ad30924da716122e0d5d9bca9) |
| 08:19:48 | admin | vault_a | `mature` | [06e932e5e609…](https://stellar.expert/explorer/testnet/tx/06e932e5e6093a08a50543b0d3c329efd052998fdec6e3f839532e18e38f0d5f) |
| 08:19:53 | admin | settlement_a | `settle_batch` | [be7fc48f223c…](https://stellar.expert/explorer/testnet/tx/be7fc48f223c32145b54148b2ad66d1435b98bba7a935145e90d74757243f944) |
| 08:19:58 | admin | vault_a | `mark_settled` | [453756b6e2df…](https://stellar.expert/explorer/testnet/tx/453756b6e2df031c88084ea240848385cb58102612bd32d6526d082f27eb8305) |

## Balances after the run (Horizon, snapshot right after this run; the upgrade demo of 11:01 UTC later reused RCLA and moved these balances)

- inv1: RCLA 0.0000000, RCLB 0.0000000, USDC 7.2000000
- inv2: RCLA 0.0000000, RCLB 0.0000000, USDC 8.8000000
- borrower: USDC 10.0000000
- treasury: USDC 0.0000000

Check: inv1 started with 12 USDC, paid 6 into each sale, got 0.3 + 0.3 coupons and 6 principal from A, and 0.6 of B's 1 USDC reserve: 7.2. inv2: 12 − 4 − 4 + 0.2 + 0.2 + 4 + 0.4 = 8.8. Borrower: 2 + 10 + 9 − 0.5 − 10.5 = 10. Every RCLA and RCLB token was burned by clawback in `settle_batch`.
