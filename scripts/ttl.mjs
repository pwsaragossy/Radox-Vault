#!/usr/bin/env node
// Shows, and with --extend renews, the time to live of both recorded testnet
// deploys (staged "testnet" and one-graph "testnet-graph"): every contract
// instance in caatinga.artifacts.json, the security token SACs and every WASM
// they run (plus the saved vault v1 and v2).
// Anyone can pay for an extension: no rights on the contracts are needed.
//
//   node scripts/ttl.mjs
//   node scripts/ttl.mjs --extend --source <any funded testnet identity>
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const argv = process.argv.slice(2);
const extend = argv.includes("--extend");
const source = argv.includes("--source") ? argv[argv.indexOf("--source") + 1] : "rcl-admin";
const MAX = 3_110_399; // testnet max_entry_ttl - 1 (`stellar network settings`)
const SLACK = 17_280; // skip what is already within a day of the maximum

function stellar(args) {
  const r = spawnSync("stellar", [...args, "--network", "testnet"], { encoding: "utf8" });
  if (r.status !== 0) throw new Error(`stellar ${args.join(" ")}\n${r.stderr || r.error}`);
  return r;
}

const read = (path) => JSON.parse(readFileSync(path, "utf8"));
const networks = read("caatinga.artifacts.json").networks;
const graph = Object.entries(networks["testnet-graph"]?.contracts ?? {}).map(([n, c]) => [`graph/${n}`, c]);
const contracts = { ...networks.testnet.contracts, ...Object.fromEntries(graph) };
const { assets } = read("deploy/testnet.json");
const saved = (v) => createHash("sha256").update(readFileSync(`deploy/wasm/repayment_vault_${v}.wasm`)).digest("hex");

const instance = (name, id) => ({
  name,
  fetch: ["contract-data", "--contract", id, "--instance"],
  extend: ["--id", id],
});
const code = (name, hash) => ({
  name: `${name} ${hash.slice(0, 8)}`,
  fetch: ["contract-code", "--wasm-hash", hash],
  extend: ["--wasm-hash", hash],
});

const wasms = new Map();
for (const [name, c] of Object.entries(contracts)) if (!wasms.has(c.wasmHash)) wasms.set(c.wasmHash, `code of ${name.replace(/_[a-e]$/, "")}`);
wasms.set(saved("v1"), "code of vault v1");
wasms.set(saved("v2"), "code of vault v2");

const entries = [
  ...Object.entries(contracts).map(([name, c]) => instance(name, c.contractId)),
  ...Object.entries(assets).map(([code_, a]) => instance(`${code_} SAC`, a.sac)),
  ...[...wasms].map(([hash, name]) => code(name, hash)),
];

function lifetime(entry) {
  const out = JSON.parse(stellar(["ledger", "entry", "fetch", ...entry.fetch, "--output", "json"]).stdout);
  if (!out.entries.length) throw new Error(`${entry.name}: not found (archived? see \`stellar contract restore\`)`);
  const until = out.entries[0].liveUntilLedgerSeq;
  return { until, left: until - out.latestLedger };
}

const days = (ledgers) => ((ledgers * 5) / 86_400).toFixed(1); // ~5 s per ledger
for (const entry of entries) {
  const before = lifetime(entry);
  let line = `${entry.name.padEnd(36)} live until ${before.until} (~${days(before.left)} days)`;
  if (extend && before.left < MAX - SLACK) {
    const r = stellar(["contract", "extend", ...entry.extend, "--ledgers-to-extend", String(MAX), "--source-account", source]);
    const hash = r.stderr.match(/Signing transaction: ([0-9a-f]{64})/)?.[1] ?? "(no hash printed)";
    const after = lifetime(entry);
    line += ` -> ${after.until} (~${days(after.left)} days) tx ${hash}`;
  }
  console.log(line);
}
