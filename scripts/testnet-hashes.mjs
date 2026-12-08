#!/usr/bin/env node
// Lists every contract call signed by the run identities since a time, from
// Horizon, with its transaction hash. The run scripts keep only the CLI's
// stdout and the hash goes to stderr; ctg deploy, wire and upgrade print none.
// So the run log takes them from the network (FRICTION-LOG item 5).
import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
const st = JSON.parse(readFileSync("deploy/testnet.json", "utf8"));
const art = JSON.parse(readFileSync("caatinga.artifacts.json", "utf8")).networks.testnet.contracts;
const names = Object.fromEntries(Object.entries(art).map(([k, v]) => [v.contractId, k]));
for (const [code, a] of Object.entries(st.assets)) names[a.sac] = `${code} SAC`;
const since = process.argv[2]; // ISO time the run started
if (!since) throw new Error("usage: node scripts/testnet-hashes.mjs <ISO start time>");
const rows = [];
for (const [role, g] of Object.entries(st.accounts)) {
  const r = await (await fetch(`https://horizon-testnet.stellar.org/accounts/${g}/operations?order=desc&limit=60`)).json();
  for (const op of r._embedded.records) {
    if (op.created_at < since || op.type !== "invoke_host_function" || op.source_account !== g) continue;
    const p = op.parameters || [];
    const dec = (x) => JSON.parse(execFileSync("stellar", ["xdr", "decode", "--type", "ScVal", "--output", "json"], { input: x.value }).toString());
    // Uploads and deploys (ctg upgrade uploads the new WASM first) carry no contract/function pair.
    const kind = /Upload/.test(op.function) ? "upload WASM" : /CreateContract/.test(op.function) ? "deploy" : null;
    const c = kind ? "-" : dec(p[0]).address, fn = kind ?? dec(p[1]).symbol;
    rows.push({ t: op.created_at, role, contract: names[c] || c, fn, hash: op.transaction_hash, ok: op.transaction_successful });
  }
}
rows.sort((a, b) => a.t.localeCompare(b.t));
console.log("| time (UTC) | signer | contract | function | tx |\n|---|---|---|---|---|");
for (const r of rows) console.log(`| ${r.t.slice(11, 19)} | ${r.role} | ${r.contract} | \`${r.fn}\` | [${r.hash.slice(0, 12)}…](https://stellar.expert/explorer/testnet/tx/${r.hash})${r.ok ? "" : " FAILED"} |`);
console.error(rows.length, "ops");
