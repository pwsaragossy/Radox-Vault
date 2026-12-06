#!/usr/bin/env node
// Both paths on testnet, against the contracts Caatinga deployed and wired.
//
//   Offering A, full cycle: raise -> Funded -> disburse -> coupon 0 -> coupon 1
//     -> mature -> settle_batch (principal back, tokens burned) -> Settled.
//   Offering B, default path: raise -> Funded -> disburse 9 of 10 (1 kept as
//     reserve) -> no payment -> declare_default after due + grace -> recover
//     -> settle_batch pro rata -> Recovered.
//
// Every step is a signed transaction; scripts/testnet-hashes.mjs lists their hashes.
// The ledger schedule is the one `scripts/schedule.mjs` wrote before deploy.
import { IDS, NETWORK, stellar, readState, contractId, waitForLedger, log } from "./lib.mjs";

const st = readState();
const A = st.accounts;
const [DUE0, DUE1] = st.schedule.dueLedgers;
const GRACE = st.schedule.graceLedgers;
const U = 10_000_000; // 1 USDC in stroops
const PRINCIPAL = 10 * U;
const COUPON = U / 2;
const SPLIT = [0.6, 0.4]; // inv1 buys 6, inv2 buys 4

function invoke(label, id, source, fn, args = {}) {
  const flat = Object.entries(args).flatMap(([k, v]) => [`--${k}`, typeof v === "string" ? v : JSON.stringify(v)]);
  const res = stellar(["contract", "invoke", "--id", id, "--source-account", source, "--network", NETWORK, "--send", "yes", "--", fn, ...flat]);

  log(`| ${label} | \`${fn}\` | ${res.out || "-"} |`);
  return res.out;
}
const read = (id, fn) => stellar(["contract", "invoke", "--id", id, "--source-account", IDS.admin, "--network", NETWORK, "--send", "no", "--", fn]).out;

function raise(x, code) {
  const sale = contractId(`sale_${x}`);
  const vault = contractId(`vault_${x}`);
  invoke(`${x.toUpperCase()} raise`, st.assets[code].sac, IDS.admin, "mint", { to: sale, amount: String(PRINCIPAL) });
  invoke(`${x.toUpperCase()} raise`, sale, IDS.admin, "set_active", { active: true });
  invoke(`${x.toUpperCase()} raise`, sale, IDS.inv1, "trade", { buyer: A.inv1, buy_token_amount: String(PRINCIPAL * SPLIT[0]) });
  invoke(`${x.toUpperCase()} raise`, sale, IDS.inv2, "trade", { buyer: A.inv2, buy_token_amount: String(PRINCIPAL * SPLIT[1]) });
  invoke(`${x.toUpperCase()} raise`, sale, IDS.admin, "close");
  invoke(`${x.toUpperCase()} raise`, sale, IDS.inv1, "claim_tokens", { buyer: A.inv1 });
  invoke(`${x.toUpperCase()} raise`, sale, IDS.inv2, "claim_tokens", { buyer: A.inv2 });
  invoke(`${x.toUpperCase()} raise`, vault, IDS.admin, "sync_raise");
  return vault;
}

const holders = [A.inv1, A.inv2];
const pro = (total) => SPLIT.map((s) => String(Math.round(total * s)));
const settleItems = (total) => holders.map((g, i) => ({ investor: g, payout: pro(total)[i] }));

log(`\n## Run ${new Date().toISOString()} (due ${DUE0}, ${DUE1}; grace ${GRACE})\n`);
log("| step | call | result |\n|---|---|---|");

const va = raise("a", "RCLA");
const vb = raise("b", "RCLB");

invoke("A disburse", va, IDS.trustee, "disburse", { amount: String(PRINCIPAL) });
invoke("B disburse", vb, IDS.trustee, "disburse", { amount: String(PRINCIPAL - U) });
invoke("A pay in", va, IDS.borrower, "pay_in", { period: 0, amount: String(COUPON) });

await waitForLedger(DUE0, "coupon 0");
invoke("A coupon 0", va, IDS.admin, "pay_coupon", { period: 0, recipients: holders, amounts: pro(COUPON), fee_recipient: A.treasury, fee: "0" });
invoke("A pay in", va, IDS.borrower, "pay_in", { period: 1, amount: String(COUPON + PRINCIPAL) });

await waitForLedger(DUE0 + GRACE + 1, "default window");
invoke("B default", vb, IDS.trustee, "declare_default", { period: 0 });
const reserve = Number(invoke("B recover", vb, IDS.trustee, "recover").replace(/"/g, ""));
invoke("B settle", contractId("settlement_b"), IDS.admin, "settle_batch", { items: settleItems(reserve), total_fee: "0" });

await waitForLedger(DUE1, "coupon 1");
invoke("A coupon 1", va, IDS.admin, "pay_coupon", { period: 1, recipients: holders, amounts: pro(COUPON), fee_recipient: A.treasury, fee: "0" });
invoke("A mature", va, IDS.admin, "mature", { amount: String(PRINCIPAL) });
invoke("A settle", contractId("settlement_a"), IDS.admin, "settle_batch", { items: settleItems(PRINCIPAL), total_fee: "0" });
invoke("A settled", va, IDS.admin, "mark_settled");

log(`\nFinal: vault_a state ${read(va, "state")} (5 = Settled), vault_b state ${read(vb, "state")} (7 = Recovered).`);
