// Shared helpers for the testnet scripts. Every external command goes through
// execFileSync with an argument array (no shell), so no value is ever parsed
// by a shell.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, existsSync, mkdirSync, appendFileSync } from "node:fs";

export const NETWORK = "testnet";
export const HORIZON = "https://horizon-testnet.stellar.org";
// Circle's testnet USDC and its Stellar Asset Contract (the address the
// contracts hard-code under the `testnet` feature).
export const USDC_ASSET = "USDC:GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5";
export const USDC_SAC = "CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA";
export const STATE_FILE = "deploy/testnet.json";
export const RUN_LOG = "docs/testnet-run.md";

// Stellar CLI identities (stored by the CLI in ~/.config/stellar, never in this repo).
export const IDS = {
  admin: "rcl-admin", // platform admin, security-token issuer, sale seller, settlement admin
  trustee: "rcl-trustee",
  borrower: "rcl-borrower",
  inv1: "rcl-inv1",
  inv2: "rcl-inv2",
  treasury: "rcl-treasury",
};

export function run(cmd, args, { allowFail = false } = {}) {
  try {
    const out = execFileSync(cmd, args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
    return { ok: true, out: out.trim(), err: "" };
  } catch (e) {
    const res = { ok: false, out: (e.stdout || "").toString().trim(), err: (e.stderr || "").toString().trim() };
    if (allowFail) return res;
    throw new Error(`${cmd} ${args.join(" ")}\n${res.err || res.out}`);
  }
}

export const stellar = (args, opts) => run("stellar", args, opts);
export const ctg = (args, opts) => run("npx", ["ctg", ...args], opts);

export function address(alias) {
  return stellar(["keys", "address", alias]).out;
}

export function readState() {
  return existsSync(STATE_FILE) ? JSON.parse(readFileSync(STATE_FILE, "utf8")) : {};
}

export function writeState(s) {
  mkdirSync("deploy", { recursive: true });
  writeFileSync(STATE_FILE, JSON.stringify(s, null, 2) + "\n");
}

export function artifacts() {
  return JSON.parse(readFileSync("caatinga.artifacts.json", "utf8"));
}

/** Contract ID Caatinga recorded for a configured contract on testnet. */
export function contractId(name) {
  const a = artifacts();
  const net = a.networks?.[NETWORK] ?? a[NETWORK];
  const entry = net?.contracts?.[name] ?? net?.[name];
  const id = entry?.contractId;
  if (!id) throw new Error(`no contractId for ${name} in caatinga.artifacts.json`);
  return id;
}

export function latestLedger() {
  return JSON.parse(stellar(["ledger", "latest", "--network", NETWORK, "--output", "json"]).out).sequence;
}

export async function waitForLedger(target, label) {
  for (;;) {
    const now = latestLedger();
    if (now >= target) return now;
    process.stdout.write(`  waiting for ledger ${target} (${label}); now ${now}\r`);
    await new Promise((r) => setTimeout(r, 5000));
  }
}

const HASH = /\b[0-9a-f]{64}\b/;

/** Pulls the transaction hash out of Stellar CLI / Caatinga output. */
export function txHash(res) {
  const m = `${res.err}\n${res.out}`.match(HASH);
  return m ? m[0] : null;
}

export function log(line) {
  console.log(line);
  appendFileSync(RUN_LOG, line + "\n");
}

export function explorerTx(hash) {
  return `https://stellar.expert/explorer/testnet/tx/${hash}`;
}
