#!/usr/bin/env node
// Writes the ledger schedule both offerings use into deploy/testnet.json,
// right before `ctg deploy` (whose postDeploy hooks pass it to
// token_sale.create and repayment_vault.configure). Absolute ledgers, as the
// contracts take them; testnet closes a ledger about every 5-6 seconds.
//
//   node scripts/schedule.mjs [due0_offset] [due1_offset] [grace]
import { readState, writeState, latestLedger } from "./lib.mjs";

const [d0 = 60, d1 = 120, grace = 12] = process.argv.slice(2).map(Number);
const now = latestLedger();
// SCHEDULE_KEY=scheduleGraph writes the one-graph deploy's schedule instead, so
// the staged deploy's st.schedule stays as recorded.
const key = process.env.SCHEDULE_KEY || "schedule";
const st = readState();
st[key] = {
  writtenAtLedger: now,
  saleDeadline: now + 3000, // escrow raise window (~4-5 h); token_sale requires one
  dueLedgers: [now + d0, now + d1],
  graceLedgers: grace,
};
writeState(st);
console.log(key, JSON.stringify(st[key]));
