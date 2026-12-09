#!/usr/bin/env node
// Offering E: offering D again (same amounts, same order), with one change for
// the demo video: the first guarantee is tried while investor one's money is
// already waiting in the sale, between the two purchases. A, B, C and D stay
// exactly as proven; E has its own sale, settlement, vault and security token
// (RCLE), deployed by Caatinga:
//
//   node scripts/offering-e.mjs setup <principal_usdc>     # RCLE, trustlines, USDC, schedule
//   WITH_OFFERING_E=1 npx ctg deploy vault_e --source rcl-admin --network testnet --no-wire
//   node scripts/offering-e.mjs run                        # wire + every step, signed
//   node scripts/testnet-hashes.mjs <ISO start>            # hashes from Horizon
//
// The order is the real one. The vault's guarantees are proven with money in
// place: after investor one pays, the trustee cannot release money while the
// raise is open; after the raise lands, nobody but the trustee can release it.
//   1 investors buy on sale_e (escrow) -> 2 sale closes, the raise lands in
//   vault_e -> 3 trustee disburses to the company -> 4 company pays in ->
//   5 vault pays coupons through the distributor (twice; the 2nd pay-in brings
//   the principal) -> 6 mature sends the principal to settlement_e, which pays
//   the investors and burns their tokens.
//
// USDC is Circle's testnet USDC (the vault and settlement reject any other SAC
// under the `testnet` feature). It is bought on the testnet DEX with XLM from
// fresh friendbot accounts that pay straight to the investors and the company.
import { appendFileSync } from "node:fs";
import { IDS, NETWORK, HORIZON, USDC_ASSET, stellar, address, readState, writeState, contractId, latestLedger, waitForLedger } from "./lib.mjs";

const LOG = "docs/testnet-run-e.md";
const U = 10_000_000; // 1 USDC in 7-decimal units
const SPLIT = [0.6, 0.4];
const COUPON_RATE = 0.05; // per period, two periods
const st = readState();
const A = st.accounts;
const mode = process.argv[2];

const out = (s) => { console.log(s); appendFileSync(LOG, s + "\n"); };
const flat = (args) => Object.entries(args).flatMap(([k, v]) => [`--${k}`, typeof v === "string" ? v : JSON.stringify(v)]);
const units = (usdc) => String(Math.round(usdc * U));

async function account(g) {
  const r = await fetch(`${HORIZON}/accounts/${g}`);
  if (!r.ok) throw new Error(`horizon ${r.status} for ${g}`);
  return r.json();
}
async function usdcOf(g) {
  const [code, issuer] = USDC_ASSET.split(":");
  const b = (await account(g)).balances.find((x) => x.asset_code === code && x.asset_issuer === issuer);
  return Number(b?.balance ?? 0);
}

if (mode === "setup") {
  const P = Number(process.argv[3]);
  if (!(P > 0)) throw new Error("usage: node scripts/offering-e.mjs setup <principal_usdc>");
  const coupon = P * COUPON_RATE;
  const admin = A.admin;

  // Security token RCLE. The admin's clawback flag was set by setup-testnet.mjs
  // before any trustline, and these trustlines are new, so clawback applies.
  const asset = `RCLE:${admin}`;
  const sac = stellar(["contract", "id", "asset", "--asset", asset, "--network", NETWORK]).out;
  if (!stellar(["contract", "info", "interface", "--id", sac, "--network", NETWORK], { allowFail: true }).ok) {
    stellar(["contract", "asset", "deploy", "--asset", asset, "--source-account", IDS.admin, "--network", NETWORK]);
    console.log(`deployed SAC for RCLE: ${sac}`);
  }
  st.assets.RCLE = { asset, sac };
  for (const role of ["inv1", "inv2"]) {
    const acc = await account(A[role]);
    if (!acc.balances.some((b) => b.asset_code === "RCLE" && b.asset_issuer === admin)) {
      stellar(["tx", "new", "change-trust", "--source-account", IDS[role], "--network", NETWORK, "--line", asset]);
      console.log(`${IDS[role]}: trustline RCLE`);
    }
  }

  // USDC: investors need their share of the raise; the company needs the two
  // coupons (the principal it returns is the money the vault released to it).
  const want = { inv1: P * SPLIT[0], inv2: P * SPLIT[1], borrower: 2 * coupon };
  let n = st.offeringE?.funders ?? st.offeringD?.funders ?? 0; // D used rcl-fund-1..6
  for (const [role, target] of Object.entries(want)) {
    for (let have = await usdcOf(A[role]); have < target; have = await usdcOf(A[role])) {
      const alias = `rcl-fund-${++n}`;
      if (!stellar(["keys", "address", alias], { allowFail: true }).ok) stellar(["keys", "generate", alias, "--network", NETWORK, "--fund"]);
      const need = target - have;
      // At most 9,900 of the 10,000 friendbot XLM per funder; the strict-send
      // path pays straight to the investor or the company.
      const quote = await (await fetch(`${HORIZON}/paths/strict-receive?source_assets=native&destination_asset_type=credit_alphanum4&destination_asset_code=USDC&destination_asset_issuer=${USDC_ASSET.split(":")[1]}&destination_amount=${need.toFixed(7)}`)).json();
      const cost = Number(quote._embedded?.records?.[0]?.source_amount ?? Infinity);
      if (cost <= 9900) {
        stellar(["tx", "new", "path-payment-strict-receive", "--source-account", alias, "--network", NETWORK,
          "--send-asset", "native", "--send-max", units(9900), "--destination", A[role], "--dest-asset", USDC_ASSET, "--dest-amount", units(need)]);
      } else {
        stellar(["tx", "new", "path-payment-strict-send", "--source-account", alias, "--network", NETWORK,
          "--send-asset", "native", "--send-amount", units(9900), "--destination", A[role], "--dest-asset", USDC_ASSET, "--dest-min", units(1)]);
      }
      console.log(`${alias} -> ${IDS[role]}: USDC now ${await usdcOf(A[role])} of ${target}`);
    }
  }

  const now = latestLedger();
  st.offeringE = {
    principalUsdc: P, couponUsdc: coupon, funders: n,
    schedule: { writtenAtLedger: now, saleDeadline: now + 3000, dueLedgers: [now + 150, now + 210], graceLedgers: 12 },
  };
  writeState(st);
  console.log(JSON.stringify(st.offeringE));
} else if (mode === "run") {
  const D = st.offeringE;
  if (!D) throw new Error("run setup first");
  const P = Number(units(D.principalUsdc));
  const C = Number(units(D.couponUsdc));
  const [DUE0, DUE1] = D.schedule.dueLedgers;
  const sale = contractId("sale_e");
  const vault = contractId("vault_e");
  const settlement = contractId("settlement_e");
  const holders = [A.inv1, A.inv2];
  const pro = (total) => SPLIT.map((s) => String(Math.round(total * s)));

  const call = (step, id, who, fn, args = {}) => {
    const r = stellar(["contract", "invoke", "--id", id, "--source-account", IDS[who], "--network", NETWORK, "--send", "yes", "--", fn, ...flat(args)]);
    out(`| ${step} | ${who} | \`${fn}\` | ${r.out || "ok"} |`);
    return r.out;
  };
  const refused = (step, id, who, fn, args = {}) => {
    const r = stellar(["contract", "invoke", "--id", id, "--source-account", IDS[who], "--network", NETWORK, "--send", "yes", "--", fn, ...flat(args)], { allowFail: true });
    if (r.ok) throw new Error(`${fn} by ${who} was expected to be refused and succeeded: ${r.out}`);
    const why = (r.err.match(/Error\(Contract, #\d+\)|Error\(Auth, \w+\)/) || ["refused"])[0];
    out(`| ${step} | ${who} | \`${fn}\` | **refused** \`${why}\` (simulation, no transaction) |`);
  };
  const read = (id, fn, args = {}) => stellar(["contract", "invoke", "--id", id, "--source-account", IDS.admin, "--network", NETWORK, "--send", "no", "--", fn, ...flat(args)]).out;

  out(`\n## Run ${new Date().toISOString()}\n`);
  out(`Offering E: ${D.principalUsdc.toLocaleString("en-US")} USDC raised (inv1 ${SPLIT[0] * 100}%, inv2 ${SPLIT[1] * 100}%), coupon ${D.couponUsdc.toLocaleString("en-US")} USDC per period, due ledgers ${DUE0}, ${DUE1}, grace ${D.schedule.graceLedgers}.`);
  out(`sale_e \`${sale}\` · vault_e \`${vault}\` · settlement_e \`${settlement}\` · distributor \`${contractId("distributor")}\` · RCLE SAC \`${st.assets.RCLE.sac}\`\n`);
  out("| step | signer | call | result |\n|---|---|---|---|");

  call("0 wire", settlement, "admin", "initialize", { admin: A.admin, usdc_sac: st.usdcSac, token_sac: st.assets.RCLE.sac, treasury: A.treasury, max_fee_bps: 500 });
  call("0 wire", sale, "admin", "create", {
    admin: A.admin, seller: A.admin, sell_token: st.assets.RCLE.sac, buy_token: st.usdcSac, treasury: A.treasury, company: vault,
    fixed_fee: "0", sell_price: "1", buy_price: "1", deadline_ledger: D.schedule.saleDeadline, min_buy_amount: "0", max_buy_per_buyer: "0", raise_mode: 1,
  });
  call("0 wire", vault, "admin", "configure", {
    trustee: A.trustee, borrower: A.borrower, usdc: st.usdcSac, coupon_amount: String(C),
    due_ledgers: D.schedule.dueLedgers, grace_ledgers: D.schedule.graceLedgers, principal: String(P),
  });

  call("1 investors buy", st.assets.RCLE.sac, "admin", "mint", { to: sale, amount: String(P) });
  call("1 investors buy", sale, "admin", "set_active", { active: true });
  call("1 investors buy", sale, "inv1", "trade", { buyer: A.inv1, buy_token_amount: pro(P)[0] });

  // The guarantee, with investor one's money waiting in the sale.
  out(`| money waiting | admin | \`get_raise\` (read) | ${read(sale, "get_raise")} |`);
  refused("guarantee: no release before the target closes", vault, "trustee", "disburse", { amount: String(P) });

  call("1 investors buy", sale, "inv2", "trade", { buyer: A.inv2, buy_token_amount: pro(P)[1] });
  call("2 sale closes", sale, "admin", "close");
  call("2 sale closes", sale, "inv1", "claim_tokens", { buyer: A.inv1 });
  call("2 sale closes", sale, "inv2", "claim_tokens", { buyer: A.inv2 });
  call("2 raise lands in vault", vault, "admin", "sync_raise");

  refused("guarantee: only the trustee releases", vault, "borrower", "disburse", { amount: String(P) });
  call("3 trustee releases", vault, "trustee", "disburse", { amount: String(P) });

  call("4 company pays in", vault, "borrower", "pay_in", { period: 0, amount: String(C) });
  await waitForLedger(DUE0, "coupon 0");
  call("5 coupon 1 of 2", vault, "admin", "pay_coupon", { period: 0, recipients: holders, amounts: pro(C), fee_recipient: A.treasury, fee: "0" });
  call("4 company pays in", vault, "borrower", "pay_in", { period: 1, amount: String(C + P) });
  await waitForLedger(DUE1, "coupon 1");
  call("5 coupon 2 of 2", vault, "admin", "pay_coupon", { period: 1, recipients: holders, amounts: pro(C), fee_recipient: A.treasury, fee: "0" });
  call("6 mature", vault, "admin", "mature", { amount: String(P) });
  call("6 settle", settlement, "admin", "settle_batch", { items: holders.map((g, i) => ({ investor: g, payout: pro(P)[i] })), total_fee: "0" });
  call("6 settled", vault, "admin", "mark_settled");

  out(`\nFinal: vault_e state ${read(vault, "state")} (5 = Settled).`);
} else {
  throw new Error("usage: node scripts/offering-e.mjs setup <principal_usdc> | run");
}
