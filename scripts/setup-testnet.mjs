#!/usr/bin/env node
// One-time testnet setup, idempotent. Run before the first `ctg deploy`.
//
//  1. Six Stellar CLI identities, funded by friendbot.
//  2. The admin account becomes the issuer of two security tokens (RCLA for
//     offering A, RCLB for offering B) with revocable + clawback flags, set
//     BEFORE any trustline exists (clawback only applies to trustlines created
//     after the flag; maturity_settlement burns tokens with clawback).
//  3. Stellar Asset Contracts for RCLA and RCLB.
//  4. Trustlines: investors for RCLA/RCLB/USDC, borrower and treasury for USDC.
//  5. Testnet USDC bought with friendbot XLM on the testnet DEX
//     (path payment strict receive): 12 per investor, 2 for the borrower.
//
// Writes the public addresses and SAC IDs to deploy/testnet.json, which
// caatinga.config.ts reads. No secret leaves the Stellar CLI's own store.
import { IDS, NETWORK, HORIZON, USDC_ASSET, USDC_SAC, stellar, address, readState, writeState } from "./lib.mjs";

const st = readState();
st.network = NETWORK;
st.usdcSac = USDC_SAC;
st.accounts = {};

for (const [role, alias] of Object.entries(IDS)) {
  if (!stellar(["keys", "address", alias], { allowFail: true }).ok) {
    stellar(["keys", "generate", alias, "--network", NETWORK, "--fund"]);
    console.log(`created and funded ${alias}`);
  }
  st.accounts[role] = address(alias);
}
const admin = st.accounts.admin;

async function account(g) {
  const r = await fetch(`${HORIZON}/accounts/${g}`);
  if (!r.ok) throw new Error(`horizon ${r.status} for ${g}`);
  return r.json();
}

// 2. issuer flags
const a = await account(admin);
if (!a.flags.auth_clawback_enabled) {
  stellar(["tx", "new", "set-options", "--source-account", IDS.admin, "--network", NETWORK, "--set-revocable", "--set-clawback-enabled"]);
  console.log("admin: revocable + clawback enabled");
}

// 3. security-token SACs
st.assets = {};
for (const code of ["RCLA", "RCLB"]) {
  const asset = `${code}:${admin}`;
  const id = stellar(["contract", "id", "asset", "--asset", asset, "--network", NETWORK]).out;
  const exists = stellar(["contract", "info", "interface", "--id", id, "--network", NETWORK], { allowFail: true }).ok;
  if (!exists) {
    stellar(["contract", "asset", "deploy", "--asset", asset, "--source-account", IDS.admin, "--network", NETWORK]);
    console.log(`deployed SAC for ${code}: ${id}`);
  }
  st.assets[code] = { asset, sac: id };
}

// 4. trustlines
async function trust(alias, g, asset) {
  const acc = await account(g);
  const [code, issuer] = asset.split(":");
  if (acc.balances.some((b) => b.asset_code === code && b.asset_issuer === issuer)) return;
  stellar(["tx", "new", "change-trust", "--source-account", alias, "--network", NETWORK, "--line", asset]);
  console.log(`${alias}: trustline ${code}`);
}
for (const role of ["inv1", "inv2"]) {
  for (const code of ["RCLA", "RCLB"]) await trust(IDS[role], st.accounts[role], st.assets[code].asset);
}
for (const role of ["inv1", "inv2", "borrower", "treasury"]) await trust(IDS[role], st.accounts[role], USDC_ASSET);

// 5. USDC from the testnet DEX
const [ucode, uissuer] = USDC_ASSET.split(":");
const want = { inv1: 12, inv2: 12, borrower: 2 };
for (const [role, units] of Object.entries(want)) {
  const acc = await account(st.accounts[role]);
  const bal = Number(acc.balances.find((b) => b.asset_code === ucode && b.asset_issuer === uissuer)?.balance ?? 0);
  if (bal >= units) continue;
  const stroops = String(Math.round((units - bal) * 1e7));
  stellar([
    "tx", "new", "path-payment-strict-receive", "--source-account", IDS[role], "--network", NETWORK,
    "--send-asset", "native", "--send-max", String(500 * 1e7),
    "--destination", st.accounts[role], "--dest-asset", USDC_ASSET, "--dest-amount", stroops,
  ]);
  console.log(`${IDS[role]}: bought ${units - bal} USDC on the testnet DEX`);
}

writeState(st);
console.log(`wrote deploy/testnet.json`);
