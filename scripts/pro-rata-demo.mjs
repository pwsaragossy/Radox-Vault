#!/usr/bin/env node
// Vault v3 on testnet: the coupon split computed on-chain from token holdings.
//
// Runs on offering B of the one-graph deploy (networks["testnet-graph"]): its
// token, RCLB, was held by no one before this run, so the holders' balances
// are exactly what this raise hands out.
//
//   setup: `ctg upgrade vault_b` puts v3 on the same contract ID (storage
//          intact), then raise -> close -> claim -> sync_raise -> disburse ->
//          pay_in for period 0. A simulated pay_coupon_pro_rata before the due
//          date must fail with NotDue (#10): that check runs after the vault
//          has read the sale's offer and every holder's balance.
//   pay:   waits for period 0's due ledger; the refused calls (duplicate
//          holder, missing holder, wrong signer) fail in simulation and never
//          reach the ledger; then the admin pays pro rata and the vault sends
//          each holder coupon * balance / principal through the distributor.
//
//   ONE_GRAPH=1 node scripts/pro-rata-demo.mjs setup
//   ONE_GRAPH=1 node scripts/pro-rata-demo.mjs pay
import { createHash } from "node:crypto";
import { readFileSync, appendFileSync } from "node:fs";
import { IDS, NETWORK, stellar, ctg, readState, latestLedger, waitForLedger, artifacts } from "./lib.mjs";

const GRAPH = "testnet-graph";
const LOG = "docs/pro-rata-run.md";
const V3 = "deploy/wasm/repayment_vault_v3.wasm";
const v3Hash = createHash("sha256").update(readFileSync(V3)).digest("hex");
const st = readState();
const A = st.accounts;
const U = 10_000_000;
const PRINCIPAL = 10 * U;
const COUPON = U / 2;
const [DUE0] = st.scheduleGraph.dueLedgers;
const id = (name) => artifacts().networks[GRAPH].contracts[name].contractId;
const vault = id("vault_b");
const sale = id("sale_b");
const rclb = st.assets.RCLB.sac;
const usdc = st.usdcSac;

const out = (s) => { s = s.split(process.cwd() + "/").join("./"); console.log(s); appendFileSync(LOG, s + "\n"); };
const step = (s) => out(`\n### ${s}\n`);
const flat = (args) => Object.entries(args).flatMap(([k, v]) => [`--${k}`, typeof v === "string" ? v : JSON.stringify(v)]);
const invoke = (id, source, fn, args, send, allowFail = false) =>
  stellar(["contract", "invoke", "--id", id, "--source-account", source, "--network", NETWORK, "--send", send, "--", fn, ...flat(args)], { allowFail });
// The CLI prints the tx hash on stderr, which run() keeps only on failure;
// the hashes come from Horizon (scripts/testnet-hashes.mjs), as in the other runs.

function call(id, source, fn, args = {}) {
  const r = invoke(id, source, fn, args, "yes");
  out(`- \`${fn}\` by ${source}: ${r.out || "ok"}`);
  return r.out;
}
function refused(id, source, fn, args, expect) {
  const r = invoke(id, source, fn, args, "yes", true);
  if (r.ok) throw new Error(`${fn} by ${source} was expected to fail and succeeded: ${r.out}`);
  const why = (r.err.match(/Error\(Contract, #\d+\)|Error\(Auth, \w+\)|Error\(\w+, \w+\)|Missing signing key for account \w+/) || ["error"])[0];
  if (expect && !why.includes(expect)) throw new Error(`${fn} by ${source} failed with ${why}, expected ${expect}\n${r.err}`);
  out(`- \`${fn}\` by ${source}: **refused** at ledger ${latestLedger()}: \`${why}\` (simulation, no transaction)`);
}
const read = (id, fn, args = {}) => invoke(id, IDS.admin, fn, args, "no").out;
const bal = (token, who) => BigInt(JSON.parse(read(token, "balance", { id: who })));

const phase = process.argv[2];
if (phase === "setup") {
  out(`\n## Pro-rata run ${new Date().toISOString()} (${GRAPH})\n`);
  out(`vault_b \`${vault}\` · sale_b \`${sale}\` · token RCLB \`${rclb}\` · v3 WASM \`${v3Hash}\``);
  out(`Terms: principal ${PRINCIPAL} stroops (10 USDC), coupon ${COUPON} (0.5 USDC) per period, period 0 due at ledger ${DUE0}.`);

  step("1. `ctg upgrade vault_b`: v2 -> v3 on the same contract ID");
  const before = { version: read(vault, "version"), state: read(vault, "state"), config: read(vault, "config"), links: read(vault, "links") };
  out(`- before: version **${before.version}**, state ${before.state}`);
  const r = ctg(["upgrade", "vault_b", "--network", GRAPH, "--source", IDS.admin, "--no-build", "--expected-hash", v3Hash]);
  out("```\n" + (r.out + "\n" + r.err).trim().split("\n").filter((l) => !/Stellar CLI .* newer|Pin Stellar CLI/.test(l)).slice(-6).join("\n") + "\n```");
  const after = { version: read(vault, "version"), state: read(vault, "state"), config: read(vault, "config"), links: read(vault, "links") };
  for (const k of ["state", "config", "links"]) if (before[k] !== after[k]) throw new Error(`storage changed across upgrade: ${k}`);
  if (after.version !== "3") throw new Error(`version after upgrade: ${after.version}`);
  out(`- after: version **${after.version}**, state ${after.state}; config and links read the same; contract ID unchanged.`);

  step("2. Raise, close, claim, sync, disburse, pay in period 0");
  call(rclb, IDS.admin, "mint", { to: sale, amount: String(PRINCIPAL) });
  call(sale, IDS.admin, "set_active", { active: true });
  call(sale, IDS.inv1, "trade", { buyer: A.inv1, buy_token_amount: String(PRINCIPAL * 0.6) });
  call(sale, IDS.inv2, "trade", { buyer: A.inv2, buy_token_amount: String(PRINCIPAL * 0.4) });
  call(sale, IDS.admin, "close");
  call(sale, IDS.inv1, "claim_tokens", { buyer: A.inv1 });
  call(sale, IDS.inv2, "claim_tokens", { buyer: A.inv2 });
  call(vault, IDS.admin, "sync_raise");
  call(vault, IDS.trustee, "disburse", { amount: String(PRINCIPAL) });
  call(vault, IDS.borrower, "pay_in", { period: 0, amount: String(COUPON) });
  out(`- RCLB held: inv1 ${bal(rclb, A.inv1)}, inv2 ${bal(rclb, A.inv2)} (sum = principal)`);

  step("3. Before the due date");
  refused(vault, IDS.admin, "pay_coupon_pro_rata", { period: 0, holders: [A.inv1, A.inv2], fee_recipient: A.treasury, fee: "0" }, "#10");
  out(`- NotDue (#10) is checked after the vault read the sale's offer and both balances, so the cross-contract reads work on testnet.`);
} else if (phase === "pay") {
  step(`4. Period 0 due (ledger ${DUE0}): refusals, then the pro-rata payment`);
  await waitForLedger(DUE0, "period 0 due");
  const both = [A.inv1, A.inv2];
  refused(vault, IDS.admin, "pay_coupon_pro_rata", { period: 0, holders: [A.inv1, A.inv1, A.inv2], fee_recipient: A.treasury, fee: "0" }, "#20");
  refused(vault, IDS.admin, "pay_coupon_pro_rata", { period: 0, holders: [A.inv1], fee_recipient: A.treasury, fee: "0" }, "#21");
  refused(vault, IDS.inv1, "pay_coupon_pro_rata", { period: 0, holders: both, fee_recipient: A.treasury, fee: "0" }, "Missing signing key for account " + A.admin); // the CLI finds no key for the admin auth the call requires
  const u0 = both.map((h) => bal(usdc, h));
  call(vault, IDS.admin, "pay_coupon_pro_rata", { period: 0, holders: both, fee_recipient: A.treasury, fee: "0" });
  const got = both.map((h, i) => bal(usdc, h) - u0[i]);
  out(`- USDC received: inv1 +${got[0]}, inv2 +${got[1]} (expected ${COUPON * 0.6} and ${COUPON * 0.4}: 0.5 USDC * 6/10 and * 4/10)`);
  if (got[0] !== BigInt(COUPON * 0.6) || got[1] !== BigInt(COUPON * 0.4)) throw new Error("payout does not match holdings");
  out(`- period_status(0): ${read(vault, "period_status", { period: 0 })}; state ${read(vault, "state")} (3 = Repaying)`);
} else {
  throw new Error("usage: pro-rata-demo.mjs setup|pay");
}
