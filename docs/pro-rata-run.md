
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

