# One graph: all 15 contracts in one `ctg deploy`

Run on 2026-12-10 (UTC), Stellar testnet, identity `rcl-admin`.

The lifecycle runs ([testnet-run.md](testnet-run.md), [testnet-run-d.md](testnet-run-d.md),
[testnet-run-e.md](testnet-run-e.md)) happened on the **staged** deploy: offerings A and B
deployed and wired as one graph on 2026-12-06, then C, D and E added one vault at a
time and wired by script, because `ctg wire` re-runs every hook and the earlier ones
were already applied ([FRICTION-LOG.md](../FRICTION-LOG.md) #4). That deploy stays
exactly as recorded, under `networks.testnet` in
[caatinga.artifacts.json](../caatinga.artifacts.json).

This run deploys **all five offerings, 15 contracts, from zero, in a single
`ctg deploy`**, and wires every one of them with `postDeploy`. It is recorded under its
own key, `networks["testnet-graph"]`, on the same testnet (same RPC and passphrase).
It proves deploy, wire and smoke for the whole graph; no lifecycle was run on it here. Later, `vault_b` was upgraded to v3 and offering B ran to its first coupon, paid pro rata: [pro-rata-run.md](pro-rata-run.md).

```bash
SCHEDULE_KEY=scheduleGraph node scripts/schedule.mjs 2000 4000 12
ONE_GRAPH=1 npx ctg deploy --network testnet-graph --source rcl-admin
ONE_GRAPH=1 npx ctg status --network testnet-graph
ONE_GRAPH=1 npx ctg smoke --network testnet-graph --source rcl-admin
```

`ONE_GRAPH=1` switches [caatinga.config.ts](../caatinga.config.ts) to the full graph: the
`testnet-graph` network, 14 `postDeploy` hooks (settlement `initialize` for A, B, D and E;
C shares `settlement_a`, as in the staged deploy; `create` and `configure` for every
sale and vault), and smoke reads against the IDs recorded for that network. Without it
the config resolves exactly as before (checked by dumping the resolved config before
and after the change: byte-identical).

## Result

- `Deploy complete`: 15 contracts, `Wire complete`: 14 hooks, exit 0, in 2 min 49 s
  (09:17:53 to 09:20:42 UTC). Recording:
  [recordings/one-graph-deploy.typescript](recordings/one-graph-deploy.typescript).
- `ctg status` lists the 15; `ctg smoke`: **`Smoke passed (40 reads)`**, each vault's
  links pointing at its own sale, the distributor and its settlement, each sale paying
  into its own vault. Recording:
  [recordings/one-graph-status-smoke.typescript](recordings/one-graph-status-smoke.typescript).
- 29 transactions, all signed by `rcl-admin`: 15 contract deploys and 14 wiring calls
  (the WASM were already installed on testnet, so no upload). `npm run verify` checks
  each hash below and fetches the 15 contracts to compare their WASM with the artifacts.
- The deploy prints "WASM for vault_x may be stale": a file-time check only. The vault
  WASM deployed is `cf61a839`, the same as
  [deploy/wasm/repayment_vault_v2.wasm](../deploy/wasm/repayment_vault_v2.wasm), and
  `ctg build` from the source of that day produced that same hash. The source is v3
  now, and `vault_b` was later upgraded to it in place
  ([pro-rata-run.md](pro-rata-run.md)); the table below is the deploy as it was made.

## Contracts

| Contract | ID | WASM |
|---|---|---|
| `distributor` | `CAQZO6ZLUCXS6ATIPMQO7CZ6VDRMONGBA4MLZX6BJ2FUWHNW32FVENXW` | `8b2be82d` |
| `sale_a` | `CDWHOAIAC7IGCNKDBD4XB2PEXQVVS7SH4E2ZMQOT2R2CJL7BYJSHF3Q7` | `5de7d443` |
| `settlement_a` | `CCXRLGXKM4SAYV3MRHCTYP2PJGO2SONNRFABZLXBTUZL7JZXL72345XO` | `40644ca4` |
| `vault_a` | `CCLKG3WVWTAKT7FET35IODF3BO6TVKZ6BLL7OYNAIWYKACLLS4M7M6FT` | `cf61a839` |
| `sale_b` | `CAPBAYMFQD6NPLUSTQJG4ANLQKBXLXGN6EIS5LNRGOBB6D5NKRMFWLJ3` | `5de7d443` |
| `settlement_b` | `CD5H6KYBDYBS5NMUER2TPCO435TS4OO2DZD7XCA4NIUJCOSJL3XNDWQU` | `40644ca4` |
| `vault_b` | `CAKKTB6RGL7SYRBQOXI2FW66CFB66KCPZL2YKW63NA7OQF2H3OTMLENT` | `cf61a839` |
| `sale_c` | `CBIUBZX3GARUVJRAQUFXPMYINL6T3HQRYANADUTEL2KBWOCO63H6CUIK` | `5de7d443` |
| `vault_c` | `CAPNY2WDRUHHGE76JPHXXCZLYFZXAYZ7M5CCYQQYQMDMVPQ4PMFFOIS2` | `cf61a839` |
| `sale_d` | `CBQE25ED564OXAEEMQSHLRE5LVPO7H3C4NGLBO2LRVOYIH73VO24R2Z5` | `5de7d443` |
| `settlement_d` | `CAGXBD32RRI7XI47KEA4NVSUL256V2QOMY3MWMUEPRW5NIHAYRI5OJ7N` | `40644ca4` |
| `vault_d` | `CCIB655L42MPWCYF6T5IWES5LFVD474F5VIVFTODOWSHFKBGHOFYBWAL` | `cf61a839` |
| `sale_e` | `CCDKDWLBFT5Y6ZAKWN4Z54FFU7Q6F6ZBQKJNY2K3XGRVXCKKE7N4GCIN` | `5de7d443` |
| `settlement_e` | `CC5HDSPN5HZ5QZHTBNVRPT7VCY3PBQIVT5ZJ4UF5DEAWAZJJSIAVKAGB` | `40644ca4` |
| `vault_e` | `CDQLTU3OBKNN7HEIFWMH5INVNUJDIJ475ITH65QTHA65IOUPZRZN2F46` | `cf61a839` |

## Transactions

From `node scripts/testnet-hashes.mjs 2026-12-10T09:17:00Z`. The deploys are listed in
the order Caatinga sent them (dependencies first); their contract IDs are in the
table above and in the recording.

| time (UTC) | signer | contract | function | tx |
|---|---|---|---|---|
| 09:18:00 | admin | - | `deploy` | [f6e09afaf423…](https://stellar.expert/explorer/testnet/tx/f6e09afaf4234bff76a8a88cb3e93a52957c284a6a405ba49f66cdc05f4d25e6) |
| 09:18:05 | admin | - | `deploy` | [0c9840b884e5…](https://stellar.expert/explorer/testnet/tx/0c9840b884e56c1a2c2b65793889753891e0b1a9c514d30cb277872cfe71022e) |
| 09:18:10 | admin | - | `deploy` | [8e19231cdb33…](https://stellar.expert/explorer/testnet/tx/8e19231cdb3339b25c910e12fd01f0ed08ebec710b8435cb65ef9ab9b4b16dad) |
| 09:18:15 | admin | - | `deploy` | [44a42ec21e4c…](https://stellar.expert/explorer/testnet/tx/44a42ec21e4c439ad090061ddff29cdca27548855405b0b753961d37ec698419) |
| 09:18:20 | admin | - | `deploy` | [89315d856300…](https://stellar.expert/explorer/testnet/tx/89315d8563006f9b00dbd8e60943f73c3a1fece0d0a6a956c44534c704dce5ae) |
| 09:18:25 | admin | - | `deploy` | [dd97df579950…](https://stellar.expert/explorer/testnet/tx/dd97df57995089ae5b46823713b54f4ec6704c2b6c758710ef5a59a37f804159) |
| 09:18:35 | admin | - | `deploy` | [0e178dc32aca…](https://stellar.expert/explorer/testnet/tx/0e178dc32aca9665f0212e6e523773b46cc521a1a16856cf6c593c439c268f64) |
| 09:18:45 | admin | - | `deploy` | [d374ba9aa189…](https://stellar.expert/explorer/testnet/tx/d374ba9aa189e21baedff9b96a92fbc79bb496a8e1d6b101a69e8e4271d70253) |
| 09:18:50 | admin | - | `deploy` | [34d630e3e09c…](https://stellar.expert/explorer/testnet/tx/34d630e3e09c0da6335835d9bade47d48f101d3807552d76b25b42548abd4d89) |
| 09:18:55 | admin | - | `deploy` | [f32bcb0956ab…](https://stellar.expert/explorer/testnet/tx/f32bcb0956abb6ce7e1132275daa95f07e7a969be3c0d4a92090e023463403a8) |
| 09:19:00 | admin | - | `deploy` | [e0859016d5ff…](https://stellar.expert/explorer/testnet/tx/e0859016d5ff58159a3ce19c88cc774404a012ad6e8492b58faf9d547b262f06) |
| 09:19:05 | admin | - | `deploy` | [c350845631a1…](https://stellar.expert/explorer/testnet/tx/c350845631a1e02d0495545ce97e3f420701e90916806e149648282ac57bf72a) |
| 09:19:10 | admin | - | `deploy` | [846ccdac910c…](https://stellar.expert/explorer/testnet/tx/846ccdac910c83eccd791ad245f6b08a5becf4593031f0f4dfa02a6d9d2927dc) |
| 09:19:20 | admin | - | `deploy` | [a12f7107d78e…](https://stellar.expert/explorer/testnet/tx/a12f7107d78e031486a8c038d83f408806de66f4c07ad98d679f6d46e8435f25) |
| 09:19:30 | admin | - | `deploy` | [9cccf4f51a2d…](https://stellar.expert/explorer/testnet/tx/9cccf4f51a2dfa9c2007a82edc6e5df98b176425c532ec7dccfa5306b42d70f1) |
| 09:19:35 | admin | `settlement_a` | `initialize` | [1b7e1c025d62…](https://stellar.expert/explorer/testnet/tx/1b7e1c025d624687c9fa62a5c0259dd7ecbfc8f4a416d200b3159d97b3b4cb29) |
| 09:19:40 | admin | `sale_a` | `create` | [a6c0b078b3d8…](https://stellar.expert/explorer/testnet/tx/a6c0b078b3d89a73e10680abddfc77e62087a672a54095634a24a08eafdad64e) |
| 09:19:45 | admin | `vault_a` | `configure` | [ff79bc0bd29d…](https://stellar.expert/explorer/testnet/tx/ff79bc0bd29d4094702692c00b7febcf722f5479b8e6fb7b2c6023de1faafbde) |
| 09:19:50 | admin | `settlement_b` | `initialize` | [09cfdddd0854…](https://stellar.expert/explorer/testnet/tx/09cfdddd0854f54d535d368868b47903740cbd37869fd75849465ed30a064966) |
| 09:19:55 | admin | `sale_b` | `create` | [ca9a3075a12b…](https://stellar.expert/explorer/testnet/tx/ca9a3075a12b5c6b72110f50caf4f901b7555330a3af8b59c3f6159039a0b944) |
| 09:20:00 | admin | `vault_b` | `configure` | [fa969685219a…](https://stellar.expert/explorer/testnet/tx/fa969685219a9e55cfbf236dff0d91485d03aea9ee65fd62c9fdaceb4d6d8b2b) |
| 09:20:05 | admin | `sale_c` | `create` | [80a31f691002…](https://stellar.expert/explorer/testnet/tx/80a31f6910022e8d4475bf054d1cdac205c085a9526e1a2514779abec4ec9a4a) |
| 09:20:10 | admin | `vault_c` | `configure` | [5576802a0576…](https://stellar.expert/explorer/testnet/tx/5576802a0576ff991004c0de18207c87c89fc1b3ca76cff4273f20e38795c15b) |
| 09:20:15 | admin | `settlement_d` | `initialize` | [6bcac5acd409…](https://stellar.expert/explorer/testnet/tx/6bcac5acd409cef69c347e933aa4f54af9535945030cdaf5209e03f3f55d158f) |
| 09:20:20 | admin | `sale_d` | `create` | [93022df9a566…](https://stellar.expert/explorer/testnet/tx/93022df9a56663c63222d7f0660f042bf7cd1560ce19179d0b02d2aa4a5b307c) |
| 09:20:25 | admin | `vault_d` | `configure` | [2181f4b0bbc3…](https://stellar.expert/explorer/testnet/tx/2181f4b0bbc35eb0d4a6bbe4b81a2bc3f64e3bc45a75281381d7fc4a0e5058be) |
| 09:20:30 | admin | `settlement_e` | `initialize` | [2eb907a1f8c3…](https://stellar.expert/explorer/testnet/tx/2eb907a1f8c3d1c948264bfcbf9b53f978b3c5886ac3aca734d0b1838252bf4e) |
| 09:20:35 | admin | `sale_e` | `create` | [17fef7df56d8…](https://stellar.expert/explorer/testnet/tx/17fef7df56d8974ee64ac1effc022d82100df7b10e1b6ffde846e8e82fe48789) |
| 09:20:40 | admin | `vault_e` | `configure` | [5f8f7b192665…](https://stellar.expert/explorer/testnet/tx/5f8f7b192665f3da72932003d3c920c35e79356148b9731476577aa2e18cb7eb) |
