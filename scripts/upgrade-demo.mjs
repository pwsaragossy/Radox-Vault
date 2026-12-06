#!/usr/bin/env node
// Vault v1 -> v2 -> v1 on testnet, on a vault with a period still open.
//
//   1. Offering C (sale_c + vault_c, deployed by `ctg deploy vault_c` with the
//      saved v1 WASM) is wired, raised and disbursed: the loan is out.
//   2. `ctg upgrade vault_c` puts v2 on the same contract ID. Storage survives:
//      state, config and links read the same before and after.
//   3. v2 only: the trustee grants period 0 more grace (`extend_grace`); anyone
//      else is refused; once the original grace is over, declare_default is
//      still refused because the extension holds it back.
//   4. Rollback. `ctg rollback` only rewrites caatinga.artifacts.json, and only
//      to a different contract ID, so it cannot undo an in-place upgrade. The
//      on-chain rollback is `ctg upgrade` again with the saved v1 WASM.
//      v1 has no extend_grace and ignores the stored extension, so default is
//      declarable at once: the rollback drops the waiver. That is the trade-off
//      of rolling back, shown here on purpose.
//
// Refused calls fail in simulation and never reach the ledger, so they have no
// hash: the log records the contract error code and the ledger instead.
//
//   WITH_OFFERING_C=1 VAULT_C_WASM=deploy/wasm/repayment_vault_v1.wasm npx ctg deploy vault_c --source rcl-admin --network testnet --no-wire
//   node scripts/upgrade-demo.mjs
import { createHash } from "node:crypto";
import { readFileSync, appendFileSync } from "node:fs";
import { IDS, NETWORK, stellar, ctg, readState, writeState, contractId, latestLedger, waitForLedger, artifacts } from "./lib.mjs";

const LOG = "docs/upgrade-run.md";
const V1 = "deploy/wasm/repayment_vault_v1.wasm";
const V2 = "deploy/wasm/repayment_vault_v2.wasm";
const sha = (f) => createHash("sha256").update(readFileSync(f)).digest("hex");
const st = readState();
const A = st.accounts;
const U = 10_000_000;
const PRINCIPAL = 10 * U;
const COUPON = U / 2;
const GRACE = 12;
const EXTRA = 120;

const out = (s) => { s = s.split(process.cwd() + "/").join("./"); console.log(s); appendFileSync(LOG, s + "\n"); };
const step = (s) => out(`\n### ${s}\n`);
const flat = (args) => Object.entries(args).flatMap(([k, v]) => [`--${k}`, typeof v === "string" ? v : JSON.stringify(v)]);

function call(id, source, fn, args = {}) {
  const r = stellar(["contract", "invoke", "--id", id, "--source-account", source, "--network", NETWORK, "--send", "yes", "--", fn, ...flat(args)]);
  out(`- \`${fn}\` by ${source}: ${r.out || "ok"}`);
  return r.out;
}
function refused(id, source, fn, args = {}) {
  const r = stellar(["contract", "invoke", "--id", id, "--source-account", source, "--network", NETWORK, "--send", "yes", "--", fn, ...flat(args)], { allowFail: true });
  if (r.ok) throw new Error(`${fn} by ${source} was expected to fail and succeeded: ${r.out}`);
  const why = (r.err.match(/Error\(Contract, #\d+\)|Error\(Auth, \w+\)|non-existent contract function|MissingValue|InvalidAction/) || [r.err.split("\n").find((l) => l.trim() && !/^ℹ|Simulating|Signing|Submitting/.test(l.trim())) || "error"])[0];
  out(`- \`${fn}\` by ${source}: **refused** at ledger ${latestLedger()}: \`${why}\` (simulation, no transaction)`);
}
const read = (id, fn, args = {}) => stellar(["contract", "invoke", "--id", id, "--source-account", IDS.admin, "--network", NETWORK, "--send", "no", "--", fn, ...flat(args)]).out;
function snapshot(v, label) {
  const s = { version: read(v, "version"), state: read(v, "state"), config: read(v, "config"), links: read(v, "links"), period0: read(v, "period_status", { period: 0 }) };
  out(`- ${label}: version **${s.version}**, state ${s.state}, period 0 ${s.period0}`);
  return s;
}
function upgrade(wasm, hash, env = {}) {
  const r = run(["upgrade", "vault_c", "--network", NETWORK, "--source", IDS.admin, "--no-build", "--expected-hash", hash], env);
  out("```\n" + r.trim().split("\n").slice(-6).join("\n") + "\n```");
}
function run(args, env) {
  // ctg with an env override (VAULT_C_WASM), still without a shell.
  const prev = { ...process.env };
  Object.assign(process.env, env);
  try {
    const r = ctg(args);
    return r.out + (r.err ? "\n" + r.err : "");
  } finally {
    for (const k of Object.keys(env)) if (prev[k] === undefined) delete process.env[k]; else process.env[k] = prev[k];
  }
}

const v1Hash = sha(V1);
const v2Hash = sha(V2);
const sale = contractId("sale_c");
const vault = contractId("vault_c");
const rcla = st.assets.RCLA.sac;
const start = latestLedger();
st.scheduleC = { writtenAtLedger: start, saleDeadline: start + 3000, dueLedgers: [start + 60, start + 120], graceLedgers: GRACE, extension: EXTRA };
writeState(st);
const [DUE0] = st.scheduleC.dueLedgers;

out(`\n## Upgrade run ${new Date().toISOString()}\n`);
out(`vault_c \`${vault}\` · sale_c \`${sale}\` · v1 WASM \`${v1Hash}\` · v2 WASM \`${v2Hash}\``);
out(`Schedule: due ${st.scheduleC.dueLedgers.join(", ")}, grace ${GRACE}; default window for period 0 opens after ledger ${DUE0 + GRACE}.`);

step("1. Offering C on v1: wire, raise, disburse");
call(sale, IDS.admin, "create", {
  admin: A.admin, seller: A.admin, sell_token: rcla, buy_token: st.usdcSac, treasury: A.treasury, company: vault,
  fixed_fee: "0", sell_price: "1", buy_price: "1", deadline_ledger: st.scheduleC.saleDeadline, min_buy_amount: "0", max_buy_per_buyer: "0", raise_mode: 1,
});
call(vault, IDS.admin, "configure", {
  trustee: A.trustee, borrower: A.borrower, usdc: st.usdcSac, coupon_amount: String(COUPON),
  due_ledgers: st.scheduleC.dueLedgers, grace_ledgers: GRACE, principal: String(PRINCIPAL),
});
call(rcla, IDS.admin, "mint", { to: sale, amount: String(PRINCIPAL) });
call(sale, IDS.admin, "set_active", { active: true });
call(sale, IDS.inv1, "trade", { buyer: A.inv1, buy_token_amount: String(PRINCIPAL * 0.6) });
call(sale, IDS.inv2, "trade", { buyer: A.inv2, buy_token_amount: String(PRINCIPAL * 0.4) });
call(sale, IDS.admin, "close");
call(sale, IDS.inv1, "claim_tokens", { buyer: A.inv1 });
call(sale, IDS.inv2, "claim_tokens", { buyer: A.inv2 });
call(vault, IDS.admin, "sync_raise");
call(vault, IDS.trustee, "disburse", { amount: String(PRINCIPAL) });
const before = snapshot(vault, "before upgrade");
refused(vault, IDS.trustee, "extend_grace", { period: 0, ledgers: EXTRA });

step("2. `ctg upgrade vault_c`: v1 -> v2 on the same contract ID");
upgrade(V2, v2Hash, { VAULT_C_WASM: V2 });
const after = snapshot(vault, "after upgrade");
for (const k of ["state", "config", "links", "period0"]) {
  if (before[k] !== after[k]) throw new Error(`storage changed across upgrade: ${k}\n${before[k]}\n${after[k]}`);
}
out(`- storage intact: state, config, links and period 0 read the same before and after; contract ID unchanged.`);

step("3. v2: the trustee extends period 0's grace");
refused(vault, IDS.borrower, "extend_grace", { period: 0, ledgers: EXTRA });
call(vault, IDS.trustee, "extend_grace", { period: 0, ledgers: EXTRA });
out(`- grace_extension(0) = ${read(vault, "grace_extension", { period: 0 })}`);
await waitForLedger(DUE0 + GRACE + 1, "original grace over");
refused(vault, IDS.trustee, "declare_default", { period: 0 });
out(`- the original window (after ledger ${DUE0 + GRACE}) is open, and default is still refused: the extension holds until ledger ${DUE0 + GRACE + EXTRA}.`);

step("4. Rollback to v1");
const r = run(["rollback", "vault_c", "--to", vault, "--network", NETWORK], {});
out("`ctg rollback vault_c --to <same id>`:\n```\n" + r.trim().split("\n").slice(-4).join("\n") + "\n```");
out(`- artifacts wasmHash after ctg rollback: \`${artifacts().networks[NETWORK].contracts.vault_c.wasmHash}\`; on-chain version still ${read(vault, "version")}. ctg rollback restores a prior contract ID, so it cannot undo an in-place upgrade.`);
upgrade(V1, v1Hash, { VAULT_C_WASM: V1 });
snapshot(vault, "after rollback");
refused(vault, IDS.trustee, "extend_grace", { period: 0, ledgers: 1 });
call(vault, IDS.trustee, "declare_default", { period: 0 });
out(`- v1 ignores the stored extension: default declared at ledger ${latestLedger()}, before ledger ${DUE0 + GRACE + EXTRA}. Rolling back drops the waiver; state ${read(vault, "state")} (6 = Defaulted).`);
