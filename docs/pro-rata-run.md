# Vault v3 on testnet: the coupon split computed on-chain

[scripts/pro-rata-demo.mjs](../scripts/pro-rata-demo.mjs) on offering B of the one-graph deploy ([one-graph-run.md](one-graph-run.md)). The vault was upgraded in place from v2 to v3, the raise ran, and period 0 was paid with `pay_coupon_pro_rata`: the vault read each holder's RCLB balance and paid 0.5 USDC as 60/40. Only one period was paid; maturity was not run on this offering.

Also simulated the same day, outside the recording: a holder list that adds `rcl-treasury`, an account with no RCLB trustline, fails with the token contract's `Error(Contract, #13)` (see README, Known limits).

## Pro-rata run 2026-12-10T09:52:58.714Z (testnet-graph)

vault_b `CAKKTB6RGL7SYRBQOXI2FW66CFB66KCPZL2YKW63NA7OQF2H3OTMLENT` · sale_b `CAPBAYMFQD6NPLUSTQJG4ANLQKBXLXGN6EIS5LNRGOBB6D5NKRMFWLJ3` · token RCLB `CAIYVHW2PL6SHVM4BUNPOSR4Z74SWZW6SEEGTCGSSJWA5YF7UULMGSTD` · v3 WASM `34f2094687e87d7bd89c01f7f9521b0f5568cbe0ccdaef1b54c305fc142acdf6`
Terms: principal 100000000 stroops (10 USDC), coupon 5000000 (0.5 USDC) per period, period 0 due at ledger 6176121.

### 1. `ctg upgrade vault_b`: v2 -> v3 on the same contract ID

- before: version **2**, state 0
```
ℹ Network: testnet-graph (flag)
✔ Upgrade complete
ℹ Contract: vault_b
ℹ Contract ID: CAKKTB6RGL7SYRBQOXI2FW66CFB66KCPZL2YKW63NA7OQF2H3OTMLENT
ℹ WASM hash: 34f2094687e87d7bd89c01f7f9521b0f5568cbe0ccdaef1b54c305fc142acdf6
ℹ Artifacts updated: ./caatinga.artifacts.json
```
- after: version **3**, state 0; config and links read the same; contract ID unchanged.

### 2. Raise, close, claim, sync, disburse, pay in period 0

- `mint` by rcl-admin: ok
- `set_active` by rcl-admin: ok
- `trade` by rcl-inv1: null
- `trade` by rcl-inv2: null
- `close` by rcl-admin: null
- `claim_tokens` by rcl-inv1: null
- `claim_tokens` by rcl-inv2: null
- `sync_raise` by rcl-admin: 1
- `disburse` by rcl-trustee: null
- `pay_in` by rcl-borrower: null
- RCLB held: inv1 60000000, inv2 40000000 (sum = principal)

### 3. Before the due date

- `pay_coupon_pro_rata` by rcl-admin: **refused** at ledger 6174559: `Error(Contract, #10)` (simulation, no transaction)
- NotDue (#10) is checked after the vault read the sale's offer and both balances, so the cross-contract reads work on testnet.


### 4. Period 0 due (ledger 6176121): refusals, then the pro-rata payment

- `pay_coupon_pro_rata` by rcl-admin: **refused** at ledger 6176126: `Error(Contract, #20)` (simulation, no transaction)
- `pay_coupon_pro_rata` by rcl-admin: **refused** at ledger 6176126: `Error(Contract, #21)` (simulation, no transaction)
- `pay_coupon_pro_rata` by rcl-inv1: **refused** at ledger 6176126: `Missing signing key for account GASREAMWK32MG6LTCLBSM35QGXV5OFRMNBKLNAST2OXHKGEPGIVLMJYQ` (simulation, no transaction)
- `pay_coupon_pro_rata` by rcl-admin: null
- USDC received: inv1 +3000000, inv2 +2000000 (expected 3000000 and 2000000: 0.5 USDC * 6/10 and * 4/10)
- period_status(0): [6176121,"5000000",true]; state 3 (3 = Repaying)

## Transactions

From `node scripts/testnet-hashes.mjs 2026-12-10T09:52:00Z`, contract IDs named (`vault_b` and `sale_b` of `networks["testnet-graph"]`). The upgrade is two transactions: `ctg upgrade` uploads the v3 WASM, then calls `upgrade`. 13 transactions, all successful; the three refusals above failed in simulation and have no hash. Terminal recordings: [recordings/pro-rata-setup.typescript](recordings/pro-rata-setup.typescript), [recordings/pro-rata-pay.typescript](recordings/pro-rata-pay.typescript) (the wrong-signer refusal is the Stellar CLI finding no key for the admin signature the call requires).

| time (UTC) | signer | contract | function | tx |
|---|---|---|---|---|
| 09:53:05 | admin | - | `upload WASM` | [a5607b68aa84…](https://stellar.expert/explorer/testnet/tx/a5607b68aa84bc96745a5f16a71c50d330f5c20c56ddd2460139158d092f15f9) |
| 09:53:10 | admin | vault_b | `upgrade` | [9eda7a8bd65b…](https://stellar.expert/explorer/testnet/tx/9eda7a8bd65b06d1308b55714462884738c0a1dc0621c66410c7668b2dbfb192) |
| 09:53:20 | admin | RCLB SAC | `mint` | [0e23b230da44…](https://stellar.expert/explorer/testnet/tx/0e23b230da44a8799a2048af10139a1af7e279a46d09523016836a7dfae3f75b) |
| 09:53:25 | admin | sale_b | `set_active` | [aeecd8faa17d…](https://stellar.expert/explorer/testnet/tx/aeecd8faa17dddaf3121bde216e0dad50a07d4414726f5b46171ba26e2df8c86) |
| 09:53:30 | inv1 | sale_b | `trade` | [fd5fced1c389…](https://stellar.expert/explorer/testnet/tx/fd5fced1c389e6296e1773fcb8324bd2c8818899285ee364626eb675c91b8a9b) |
| 09:53:35 | inv2 | sale_b | `trade` | [5a0ecdf31459…](https://stellar.expert/explorer/testnet/tx/5a0ecdf31459ea785ac4f5be1fdd48e8ebf10c25bccad5aadd57209c639701a9) |
| 09:53:40 | admin | sale_b | `close` | [3784dd1ab428…](https://stellar.expert/explorer/testnet/tx/3784dd1ab428ca9048b1a0ff4de714717ea9c6a5abb683bce4af65e57f07f983) |
| 09:53:45 | inv1 | sale_b | `claim_tokens` | [de10de34e9ff…](https://stellar.expert/explorer/testnet/tx/de10de34e9ff166f139af1e9707b73560270d98459cbaea3db29e023a16c27b3) |
| 09:53:50 | inv2 | sale_b | `claim_tokens` | [88b5457416f7…](https://stellar.expert/explorer/testnet/tx/88b5457416f7bcda7fa7ac856957b1e443db41243acaf544650b3dc5bf65a280) |
| 09:53:55 | admin | vault_b | `sync_raise` | [643c3514046b…](https://stellar.expert/explorer/testnet/tx/643c3514046bdf89db8d8f462e0ede20f175b317e9981edfaf6b55af238471ec) |
| 09:54:00 | trustee | vault_b | `disburse` | [3f24ea3e4da5…](https://stellar.expert/explorer/testnet/tx/3f24ea3e4da50b0e5f311a8355c6fcf7bc3a325ae6532f8bc6c06daf75c74d61) |
| 09:54:05 | borrower | vault_b | `pay_in` | [8abcd6269377…](https://stellar.expert/explorer/testnet/tx/8abcd6269377547a8195ddcb077672c32c6b5664de9659d0958a4213501483e9) |
| 12:04:50 | admin | vault_b | `pay_coupon_pro_rata` | [2da50a7c6362…](https://stellar.expert/explorer/testnet/tx/2da50a7c63628dd1e5992f9e9a1f54496c058c4f5760f3360f4fbbeda829bceb) |
