#!/usr/bin/env node
// Checks the recorded testnet run against the network, with no keys:
//   1. every transaction hash cited in README.md and docs/*.md exists and succeeded (Horizon);
//   2. every contract in caatinga.artifacts.json is on-chain and runs the WASM the artifacts record
//      (stellar contract fetch + sha256, the trustless check);
//   3. the saved vault WASM files in deploy/wasm/ hash to the v1 and v2 the docs cite.
// Needs Node 22 and the Stellar CLI. Exit code 0 only if every check passes.
import { readFileSync, readdirSync, mkdtempSync, rmSync } from "node:fs";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";

const HORIZON = process.env.HORIZON_URL || "https://horizon-testnet.stellar.org";
const sha256 = (buf) => createHash("sha256").update(buf).digest("hex");
const art = JSON.parse(readFileSync("caatinga.artifacts.json", "utf8")).networks.testnet.contracts;
const wasmHashes = new Set(Object.values(art).map((c) => c.wasmHash));
let failed = 0;
const fail = (msg) => { failed++; console.log(`  ✗ ${msg}`); };

// 1. Transactions
const docs = ["README.md", ...readdirSync("docs").filter((f) => f.endsWith(".md")).map((f) => join("docs", f))];
const cited = new Set();
for (const f of docs) for (const h of readFileSync(f, "utf8").match(/\b[0-9a-f]{64}\b/g) || []) cited.add(h);
for (const h of wasmHashes) cited.delete(h);
for (const f of readdirSync("deploy/wasm")) cited.delete(sha256(readFileSync(join("deploy/wasm", f))));
console.log(`1. ${cited.size} transaction hashes cited in README.md and docs/`);
let ok = 0;
for (const h of cited) {
  const r = await fetch(`${HORIZON}/transactions/${h}`);
  if (r.status !== 200) { fail(`${h.slice(0, 12)}… not found (HTTP ${r.status})`); continue; }
  const tx = await r.json();
  if (tx.successful !== true) fail(`${h.slice(0, 12)}… failed on-chain`);
  else ok++;
}
console.log(`  ✓ ${ok}/${cited.size} found and successful`);

// 2. Contracts
const dir = mkdtempSync(join(tmpdir(), "verify-"));
const names = Object.keys(art);
console.log(`2. ${names.length} contracts in caatinga.artifacts.json`);
ok = 0;
for (const name of names) {
  const { contractId, wasmHash } = art[name];
  const out = join(dir, `${name}.wasm`);
  try {
    execFileSync("stellar", ["contract", "fetch", "--id", contractId, "--network", "testnet", "--out-file", out], { stdio: "pipe" });
  } catch {
    fail(`${name} ${contractId.slice(0, 8)}… not found on testnet`);
    continue;
  }
  const onChain = sha256(readFileSync(out));
  if (onChain !== wasmHash) fail(`${name} runs ${onChain.slice(0, 8)}, artifacts say ${wasmHash.slice(0, 8)}`);
  else ok++;
}
rmSync(dir, { recursive: true, force: true });
console.log(`  ✓ ${ok}/${names.length} on-chain, WASM equal to the artifacts`);

// 3. Saved vault WASM (v1 and v2 used by the upgrade demo)
console.log("3. saved vault WASM in deploy/wasm/");
for (const f of readdirSync("deploy/wasm").sort()) {
  const h = sha256(readFileSync(join("deploy/wasm", f)));
  const used = [...Object.entries(art)].filter(([, c]) => c.wasmHash === h).map(([n]) => n);
  if (!used.length) fail(`${f} ${h.slice(0, 8)} is not deployed anywhere in the artifacts`);
  else console.log(`  ✓ ${f} ${h.slice(0, 8)} runs in ${used.join(", ")}`);
}

console.log(failed ? `\n${failed} check(s) failed` : "\nAll checks passed");
process.exit(failed ? 1 : 0);
