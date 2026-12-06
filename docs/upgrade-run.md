
## Upgrade run 2026-12-06T11:01:17.483Z

vault_c `CCQ4DN66YLSVIHBFOCACZHOMV7E7GWQ2U54H5KCEKP3O2GODHT5XJIOY` · sale_c `CAMOY47CEC6Z3RYMXZOLMDVRKE64CI3ZGXG5G4JPA3DHYA22WKIUSPIR` · v1 WASM `00083fcf4acdf121b8120a23146f8088a907423063e5267bd2c4959e982f9357` · v2 WASM `cf61a8398fbb87e593914b3887b42f85a5c6bf29b9ca4e9a527623c1e9dc28df`
Schedule: due 6106305, 6106365, grace 12; default window for period 0 opens after ledger 6106317.

### 1. Offering C on v1: wire, raise, disburse

- `create` by rcl-admin: null
- `configure` by rcl-admin: null
- `mint` by rcl-admin: ok
- `set_active` by rcl-admin: ok
- `trade` by rcl-inv1: null
- `trade` by rcl-inv2: null
- `close` by rcl-admin: null
- `claim_tokens` by rcl-inv1: null
- `claim_tokens` by rcl-inv2: null
- `sync_raise` by rcl-admin: 1
- `disburse` by rcl-trustee: null
- before upgrade: version **1**, state 2, period 0 [6106305,"0",false]
- `extend_grace` by rcl-trustee: **refused** at ledger 6106257: `error: unrecognized subcommand 'extend_grace'` (simulation, no transaction)

### 2. `ctg upgrade vault_c`: v1 -> v2 on the same contract ID

```
ℹ Network: testnet (flag)
✔ Upgrade complete
ℹ Contract: vault_c
ℹ Contract ID: CCQ4DN66YLSVIHBFOCACZHOMV7E7GWQ2U54H5KCEKP3O2GODHT5XJIOY
ℹ WASM hash: cf61a8398fbb87e593914b3887b42f85a5c6bf29b9ca4e9a527623c1e9dc28df
ℹ Artifacts updated: ./caatinga.artifacts.json
```
- after upgrade: version **2**, state 2, period 0 [6106305,"0",false]
- storage intact: state, config, links and period 0 read the same before and after; contract ID unchanged.

### 3. v2: the trustee extends period 0's grace

- `extend_grace` by rcl-borrower: **refused** at ledger 6106261 (simulation, no transaction; the log line kept only the CLI's progress line, not the error code. The script now skips those lines. Grace stayed 0 until the trustee's call below, and `extend_grace_only_by_the_trustee` covers the auth rule in the unit tests.)
- `extend_grace` by rcl-trustee: 120
- grace_extension(0) = 120
- `declare_default` by rcl-trustee: **refused** at ledger 6106318: `Error(Contract, #14)` (simulation, no transaction)
- the original window (after ledger 6106317) is open, and default is still refused: the extension holds until ledger 6106437.

### 4. Rollback to v1

`ctg rollback vault_c --to <same id>`:
```
✔ Artifact rollback complete
ℹ Contract: vault_c
ℹ Active contract ID: CCQ4DN66YLSVIHBFOCACZHOMV7E7GWQ2U54H5KCEKP3O2GODHT5XJIOY
ℹ Updated: ./caatinga.artifacts.json
```
- artifacts wasmHash after ctg rollback: `cf61a8398fbb87e593914b3887b42f85a5c6bf29b9ca4e9a527623c1e9dc28df`; on-chain version still 2. ctg rollback restores a prior contract ID, so it cannot undo an in-place upgrade.
```
ℹ Network: testnet (flag)
✔ Upgrade complete
ℹ Contract: vault_c
ℹ Contract ID: CCQ4DN66YLSVIHBFOCACZHOMV7E7GWQ2U54H5KCEKP3O2GODHT5XJIOY
ℹ WASM hash: 00083fcf4acdf121b8120a23146f8088a907423063e5267bd2c4959e982f9357
ℹ Artifacts updated: ./caatinga.artifacts.json
```
- after rollback: version **1**, state 2, period 0 [6106305,"0",false]
- `extend_grace` by rcl-trustee: **refused** at ledger 6106320: `error: unrecognized subcommand 'extend_grace'` (simulation, no transaction)
- `declare_default` by rcl-trustee: null
- v1 ignores the stored extension: default declared at ledger 6106322, before ledger 6106437. Rolling back drops the waiver; state 6 (6 = Defaulted).

### Signed transactions (Horizon)

18 transactions, none failed. The rollback `upgrade` has no upload before it: the v1 WASM was already on the network.

| time (UTC) | signer | contract | function | tx |
|---|---|---|---|---|
| 11:01:03 | admin | - | `deploy` | [91c9639d989b…](https://stellar.expert/explorer/testnet/tx/91c9639d989b413efa569597e3d267f9e69f31b8ecb1270653f9eda22bcab66c) |
| 11:01:08 | admin | - | `deploy` | [484fd3eeb2d2…](https://stellar.expert/explorer/testnet/tx/484fd3eeb2d285868531b8b411913a2256ebab5ad749e170bcef38a5eb523d0d) |
| 11:01:23 | admin | sale_c | `create` | [eea5aa9c21eb…](https://stellar.expert/explorer/testnet/tx/eea5aa9c21eb54f78b422e33f741effeae1a3a749248fc152b2b671029b2f322) |
| 11:01:28 | admin | vault_c | `configure` | [7de4b60764c0…](https://stellar.expert/explorer/testnet/tx/7de4b60764c06c9b1d8e2e4efb8f09b993150d7e9210ca57b0b02e61a8f37de9) |
| 11:01:33 | admin | RCLA SAC | `mint` | [9b0d1370045e…](https://stellar.expert/explorer/testnet/tx/9b0d1370045ef96dac506b4212d9e9204acbab6f4e4282a9b2e504150baa6d02) |
| 11:01:38 | admin | sale_c | `set_active` | [b5db755615f1…](https://stellar.expert/explorer/testnet/tx/b5db755615f19c4ec24ef0b71bfc846965ca850cb5f365e3591dd1b88d3d284d) |
| 11:01:43 | inv1 | sale_c | `trade` | [9e613b76c45f…](https://stellar.expert/explorer/testnet/tx/9e613b76c45f0ad0cb5fa40c5dc69addaab525c552965bf594b0dad1bd6ca0f1) |
| 11:01:48 | inv2 | sale_c | `trade` | [32c7cf36f701…](https://stellar.expert/explorer/testnet/tx/32c7cf36f701f417e01bfab11c2dc2d55da506adfec668583bcabe82a8f9ee22) |
| 11:01:53 | admin | sale_c | `close` | [49661f041a9b…](https://stellar.expert/explorer/testnet/tx/49661f041a9b4b1520e26bb4fbc83db11a87008c0990fb231a210f8eb1296218) |
| 11:01:58 | inv1 | sale_c | `claim_tokens` | [cb1a2640615f…](https://stellar.expert/explorer/testnet/tx/cb1a2640615fb92ea928323c8751eb93de04194dab0a771384400735b3798899) |
| 11:02:03 | inv2 | sale_c | `claim_tokens` | [ef407202b19f…](https://stellar.expert/explorer/testnet/tx/ef407202b19ff18e576443f12deb520f6468fb623ba66692db9e653e0a065ca4) |
| 11:02:08 | admin | vault_c | `sync_raise` | [9be7930cefda…](https://stellar.expert/explorer/testnet/tx/9be7930cefda640504b09754dc1f3bb2c3afd3411bd0becde8293fe11876149b) |
| 11:02:13 | trustee | vault_c | `disburse` | [091d6e6b4441…](https://stellar.expert/explorer/testnet/tx/091d6e6b4441a0a92d2f6d357a2c9ec9cefbf07c25693aa793a461f7cfab644c) |
| 11:02:23 | admin | - | `upload WASM` | [fea415974de1…](https://stellar.expert/explorer/testnet/tx/fea415974de10225eedcea384ed0f7a23a38f41f05bb504ce46161ffa7c0796b) |
| 11:02:28 | admin | vault_c | `upgrade` | [fc96e453822d…](https://stellar.expert/explorer/testnet/tx/fc96e453822d4b2f41b0000e010576f9ee38cb8118907bff12afd194e25e25ea) |
| 11:02:38 | trustee | vault_c | `extend_grace` | [2d5c4718ca6b…](https://stellar.expert/explorer/testnet/tx/2d5c4718ca6bb66e28483946facc48a4466dc1ca8064c76b2c15e33687adf4e0) |
| 11:07:28 | admin | vault_c | `upgrade` | [70338f810e9f…](https://stellar.expert/explorer/testnet/tx/70338f810e9f3c66da9d3f3c32ff860ae40dbe6cb729b8cae3662da42a25ad8c) |
| 11:07:38 | trustee | vault_c | `declare_default` | [6b2090420d22…](https://stellar.expert/explorer/testnet/tx/6b2090420d223408fd57ce4818c2cabec2000bfaad7c14f7a8122d0262e0f1b0) |
18 ops

Terminal recording of the whole run: `docs/recordings/upgrade-rollback.typescript` (replay with `script -p docs/recordings/upgrade-rollback.typescript`).
