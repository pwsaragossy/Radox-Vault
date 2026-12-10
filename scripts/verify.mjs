#!/usr/bin/env node
// Checks the recorded testnet run against the network, with no keys:
//   1. every transaction hash cited in the root and docs/ Markdown exists and succeeded (Horizon;
//      links to the public explorer are checked on mainnet, the rest on testnet);
//   2. every contract in caatinga.artifacts.json is on-chain and runs the WASM the artifacts record
//      (stellar contract fetch + sha256, the trustless check), in both recorded deploys: "testnet"
//      (staged; the lifecycle runs) and "testnet-graph" (all 15 in one ctg deploy);
//   3. the saved vault WASM files in deploy/wasm/ hash to the v1 and v2 the docs cite.
// Needs Node 22 and the Stellar CLI. Exit code 0 only if every check passes.
import { readFileSync, readdirSync, mkdtempSync, rmSync } from "node:fs";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";

const HORIZON = "https://horizon-testnet.stellar.org";
const RPC = "https://soroban-testnet.stellar.org";
const PASSPHRASE = "Test SDF Network ; September 2015";
const sha256 = (buf) => createHash("sha256").update(buf).digest("hex");
const networks = JSON.parse(readFileSync("caatinga.artifacts.json", "utf8")).networks;
const art = networks.testnet.contracts; // staged deploy: the v1/v2 check in step 3 is about this one
const DEPLOYS = ["testnet", "testnet-graph"];
const wasmHashes = new Set(DEPLOYS.flatMap((n) => Object.values(networks[n]?.contracts ?? {}).map((c) => c.wasmHash)));
let failed = 0;
const fail = (msg) => { failed++; console.log(`  ✗ ${msg}`); };

// 1. Transactions
const root = (await (await fetch(HORIZON)).json()).network_passphrase;
if (root !== PASSPHRASE) throw new Error(`Horizon is not testnet: ${root}`);
const docs = [...readdirSync(".").filter((f) => f.endsWith(".md")), ...readdirSync("docs").filter((f) => f.endsWith(".md")).map((f) => join("docs", f))];
const cited = new Set();
for (const f of docs) for (const h of readFileSync(f, "utf8").match(/\b[0-9a-f]{64}\b/g) || []) cited.add(h);
const mainnet = new Set();
for (const f of docs) for (const m of readFileSync(f, "utf8").matchAll(/explorer\/public\/tx\/([0-9a-f]{64})/g)) { mainnet.add(m[1]); cited.delete(m[1]); }
for (const h of wasmHashes) cited.delete(h);
for (const f of readdirSync("deploy/wasm")) cited.delete(sha256(readFileSync(join("deploy/wasm", f))));
console.log(`1. ${cited.size} transaction hashes cited in ${docs.join(", ")}`);
if (!cited.size) fail("no transaction hash found");
let ok = 0;
for (const h of cited) {
  let r;
  for (let i = 0; i < 4; i++) {
    r = await fetch(`${HORIZON}/transactions/${h}`);
    if (r.status !== 429) break;
    await new Promise((s) => setTimeout(s, 2000 * (i + 1)));
  }
  if (r.status !== 200) { fail(`${h.slice(0, 12)}… not found (HTTP ${r.status})`); continue; }
  const tx = await r.json();
  if (tx.successful !== true) fail(`${h.slice(0, 12)}… failed on-chain`);
  else ok++;
}
console.log(`  ✓ ${ok}/${cited.size} found and successful`);
if (mainnet.size) {
  let okm = 0;
  for (const h of mainnet) {
    const r = await fetch(`https://horizon.stellar.org/transactions/${h}`);
    if (r.status === 200 && (await r.json()).successful === true) okm++;
    else fail(`mainnet ${h.slice(0, 12)}… not found or failed`);
  }
  console.log(`  ✓ ${okm}/${mainnet.size} mainnet transactions (PRE-EXISTING.md, production) found and successful`);
}

// 2. Contracts
const dir = mkdtempSync(join(tmpdir(), "verify-"));
try { execFileSync("stellar", ["--version"], { stdio: "pipe" }); } catch { throw new Error("the Stellar CLI (stellar) is required"); }
for (const deploy of DEPLOYS) {
  const contracts = networks[deploy]?.contracts ?? {};
  const names = Object.keys(contracts);
  console.log(`2. ${names.length} contracts in caatinga.artifacts.json, deploy "${deploy}"`);
  if (!names.length) { fail(`no contract in deploy "${deploy}"`); continue; }
  ok = 0;
  for (const name of names) {
    const { contractId, wasmHash } = contracts[name];
    const out = join(dir, `${deploy}-${name}.wasm`);
    try {
      execFileSync("stellar", ["contract", "fetch", "--id", contractId, "--rpc-url", RPC, "--network-passphrase", PASSPHRASE, "--out-file", out], { stdio: "pipe" });
    } catch {
      fail(`${deploy}/${name} ${contractId.slice(0, 8)}… not found on testnet`);
      continue;
    }
    const onChain = sha256(readFileSync(out));
    if (onChain !== wasmHash) fail(`${deploy}/${name} runs ${onChain.slice(0, 8)}, artifacts say ${wasmHash.slice(0, 8)}`);
    else ok++;
  }
  console.log(`  ✓ ${ok}/${names.length} on-chain, WASM equal to the artifacts`);
}
rmSync(dir, { recursive: true, force: true });

// 3. Saved vault WASM (v1 and v2 used by the upgrade demo), in the staged deploy
console.log("3. saved vault WASM in deploy/wasm/, staged deploy");
for (const f of ["repayment_vault_v1.wasm", "repayment_vault_v2.wasm"]) if (!readdirSync("deploy/wasm").includes(f)) fail(`deploy/wasm/${f} missing`);
for (const f of readdirSync("deploy/wasm").sort()) {
  const h = sha256(readFileSync(join("deploy/wasm", f)));
  const used = [...Object.entries(art)].filter(([, c]) => c.wasmHash === h).map(([n]) => n);
  if (!used.length) fail(`${f} ${h.slice(0, 8)} is not deployed anywhere in the artifacts`);
  else console.log(`  ✓ ${f} ${h.slice(0, 8)} runs in ${used.join(", ")}`);
}

console.log(failed ? `\n${failed} check(s) failed` : "\nAll checks passed");
process.exit(failed ? 1 : 0);
