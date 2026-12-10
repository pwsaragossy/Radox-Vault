// Offerings A and B by default (seven contracts, one dependency graph); C, D and E opt in
// (15 contracts in the recorded deploy).
//
//   offering A (full cycle):   sale_a, settlement_a, vault_a
//   offering B (default path): sale_b, settlement_b, vault_b
//   shared coupon pipe:        distributor
//
// Each vault's constructor takes its sale, the distributor and its settlement
// (`${contracts.X.contractId}`), so Caatinga deploys those first. postDeploy
// then wires them: settlement.initialize, sale.create with company = the vault
// (the raise lands in the vault), and vault.configure with the terms.
//
// Public addresses and the ledger schedule come from deploy/testnet.json,
// written by scripts/setup-testnet.mjs and scripts/schedule.mjs. No secret
// is read here: signing stays with the Stellar CLI identities.
import { existsSync, readFileSync } from "node:fs";
import { defineConfig } from "@caatinga/core";

const st = JSON.parse(readFileSync(new URL("./deploy/testnet.json", import.meta.url), "utf8"));
const sched = st.schedule ?? { saleDeadline: 1, dueLedgers: [1, 2], graceLedgers: 1 };

// One graph: ONE_GRAPH=1 with --network testnet-graph deploys all five offerings
// (15 contracts) and wires every one of them with postDeploy, in a single
// `ctg deploy`. It is a second deploy on the same testnet, recorded under its
// own key in caatinga.artifacts.json, so the staged deploy (offerings A and B
// by graph, C, D and E added later), where the lifecycle runs happened, stays
// exactly as proven. Its schedule is st.scheduleGraph
// (SCHEDULE_KEY=scheduleGraph node scripts/schedule.mjs ...).
//   ONE_GRAPH=1 npx ctg deploy --network testnet-graph --source rcl-admin
const ONE_GRAPH = process.env.ONE_GRAPH === "1";
const GRAPH_NETWORK = "testnet-graph";

// ctg resolves string args as CLI identity aliases and rejects a literal
// contract address (C...); a leading backslash passes it through as written.
const lit = (c: string) => "\\" + c;

const BUILD = ["--no-default-features", "--features", "testnet"];
const wasm = (name: string) => `contracts/${name}/target/wasm32v1-none/release/${name}.wasm`;
const contract = (name: string, extra: Record<string, unknown> = {}) => ({
  path: `contracts/${name}`,
  wasm: wasm(name),
  buildFeatures: BUILD,
  ...extra,
});

// 7 decimals: 10 USDC raised per offering, 0.5 USDC coupon per period.
const PRINCIPAL = 100_000_000;
const COUPON = 5_000_000;

type Terms = { schedule: typeof sched; principal: number; coupon: number; settlement: string; initSettlement: boolean };
const ownTerms = (x: string): Terms => ({
  schedule: sched,
  principal: PRINCIPAL,
  coupon: COUPON,
  settlement: `settlement_${x}`,
  initSettlement: true,
});

// The wiring of one offering: settlement.initialize (unless shared), sale.create
// with company = the vault, vault.configure with the terms.
const hooks = (x: string, code: string, terms: Terms = ownTerms(x)) => [
  ...(terms.initSettlement
    ? [
        {
          contract: terms.settlement,
          method: "initialize",
          args: {
            admin: "${source.address}",
            usdc_sac: lit(st.usdcSac),
            token_sac: lit(st.assets[code].sac),
            treasury: st.accounts.treasury,
            max_fee_bps: 500,
          },
        },
      ]
    : []),
  {
    contract: `sale_${x}`,
    method: "create",
    args: {
      admin: "${source.address}",
      seller: "${source.address}",
      sell_token: lit(st.assets[code].sac),
      buy_token: lit(st.usdcSac),
      treasury: st.accounts.treasury,
      company: lit("${contracts.vault_" + x + ".contractId}"),
      fixed_fee: 0,
      sell_price: 1,
      buy_price: 1,
      deadline_ledger: terms.schedule.saleDeadline,
      min_buy_amount: 0,
      max_buy_per_buyer: 0,
      raise_mode: 1, // escrow: money waits until the target closes
    },
  },
  {
    contract: `vault_${x}`,
    method: "configure",
    args: {
      trustee: st.accounts.trustee,
      borrower: st.accounts.borrower,
      usdc: lit(st.usdcSac),
      coupon_amount: terms.coupon,
      due_ledgers: lit(JSON.stringify(terms.schedule.dueLedgers)),
      grace_ledgers: terms.schedule.graceLedgers,
      principal: terms.principal,
    },
  },
];

const offering = (x: "a" | "b", code: "RCLA" | "RCLB") => ({
  contracts: {
    [`sale_${x}`]: contract("token_sale"),
    [`settlement_${x}`]: contract("maturity_settlement"),
    [`vault_${x}`]: contract("repayment_vault", {
      dependsOn: [`sale_${x}`, "distributor", `settlement_${x}`],
      deployArgs: {
        admin: "${source.address}",
        sale: `\${contracts.sale_${x}.contractId}`,
        distributor: "${contracts.distributor.contractId}",
        settlement: `\${contracts.settlement_${x}.contractId}`,
      },
    }),
  },
  postDeploy: hooks(x, code),
});

// Offering C exists for the v1 -> v2 upgrade demo (scripts/upgrade-demo.mjs):
// a vault with a period still open, so extend_grace can be shown live. It has
// no postDeploy hooks because `ctg wire` re-runs every hook and A and B are
// already initialized (FRICTION-LOG item 4); the demo script wires it.
// It reuses settlement_a as its settlement link: the demo never recovers.
// VAULT_C_WASM points `ctg upgrade vault_c --no-build` at the saved v1 WASM
// for the on-chain rollback (`ctg rollback` only rewrites the artifacts file).
// C joins the graph once it is deployed (it is in the artifacts) or when asked
// for with WITH_OFFERING_C=1, so a fresh `ctg deploy` builds and smokes A and B only.
const artifactsFile = new URL("./caatinga.artifacts.json", import.meta.url);
const withC =
  ONE_GRAPH ||
  process.env.WITH_OFFERING_C === "1" ||
  (existsSync(artifactsFile) && !!JSON.parse(readFileSync(artifactsFile, "utf8")).networks?.testnet?.contracts?.vault_c);
// Contract IDs Caatinga recorded, so the smoke checks the wiring itself:
// each vault's links point at its own sale, the distributor and its settlement,
// and each sale pays into its own vault. Before the first deploy there are no
// IDs yet and these reads only check that the call answers.
const recorded: Record<string, { contractId: string }> = existsSync(artifactsFile)
  ? JSON.parse(readFileSync(artifactsFile, "utf8")).networks?.[ONE_GRAPH ? GRAPH_NETWORK : "testnet"]?.contracts ?? {}
  : {};
const idOf = (name: string) => recorded[name]?.contractId ?? "";
const settlementOf = (x: string) => (x === "c" ? "settlement_a" : `settlement_${x}`);

// Offering D: the demo-video run at a realistic size (scripts/offering-d.mjs).
// Its own sale, settlement and vault, and its own security token (RCLD), so A,
// B and C stay exactly as proven. Like C it has no postDeploy hooks (`ctg wire`
// re-runs every hook, FRICTION-LOG item 4): the script initializes and wires it.
//   WITH_OFFERING_D=1 npx ctg deploy vault_d --source rcl-admin --network testnet --no-wire
const withD = ONE_GRAPH || process.env.WITH_OFFERING_D === "1" || !!recorded.vault_d;
const D = {
  sale_d: contract("token_sale"),
  settlement_d: contract("maturity_settlement"),
  vault_d: contract("repayment_vault", {
    dependsOn: ["sale_d", "distributor", "settlement_d"],
    deployArgs: {
      admin: "${source.address}",
      sale: "${contracts.sale_d.contractId}",
      distributor: "${contracts.distributor.contractId}",
      settlement: "${contracts.settlement_d.contractId}",
    },
  }),
};

// Offering E: offering D again, with the first guarantee tried after investor
// one pays (scripts/offering-e.mjs). Same shape as D; A-D are not touched.
//   WITH_OFFERING_E=1 npx ctg deploy vault_e --source rcl-admin --network testnet --no-wire
const withE = ONE_GRAPH || process.env.WITH_OFFERING_E === "1" || !!recorded.vault_e;
const E = {
  sale_e: contract("token_sale"),
  settlement_e: contract("maturity_settlement"),
  vault_e: contract("repayment_vault", {
    dependsOn: ["sale_e", "distributor", "settlement_e"],
    deployArgs: {
      admin: "${source.address}",
      sale: "${contracts.sale_e.contractId}",
      distributor: "${contracts.distributor.contractId}",
      settlement: "${contracts.settlement_e.contractId}",
    },
  }),
};

const C = {
  sale_c: contract("token_sale"),
  vault_c: contract("repayment_vault", {
    ...(process.env.VAULT_C_WASM ? { wasm: process.env.VAULT_C_WASM } : {}),
    dependsOn: ["sale_c", "distributor", "settlement_a"],
    deployArgs: {
      admin: "${source.address}",
      sale: "${contracts.sale_c.contractId}",
      distributor: "${contracts.distributor.contractId}",
      settlement: "${contracts.settlement_a.contractId}",
    },
  }),
};

const A = offering("a", "RCLA");
const B = offering("b", "RCLB");

// One graph only: C, D and E wired by postDeploy too, on a fresh schedule. C
// keeps its shape (RCLA, terms of A, settlement_a shared, so not initialized
// twice); D and E keep their own tokens and the 100,000 USDC terms of their runs.
const usdcUnits = (n: number) => Math.round(n * 10_000_000);
const gsched = st.scheduleGraph ?? sched;
const graphHooks = ONE_GRAPH
  ? [
      ...hooks("a", "RCLA", { ...ownTerms("a"), schedule: gsched }),
      ...hooks("b", "RCLB", { ...ownTerms("b"), schedule: gsched }),
      ...hooks("c", "RCLA", { ...ownTerms("c"), schedule: gsched, settlement: "settlement_a", initSettlement: false }),
      ...hooks("d", "RCLD", {
        ...ownTerms("d"),
        schedule: gsched,
        principal: usdcUnits(st.offeringD?.principalUsdc ?? 10),
        coupon: usdcUnits(st.offeringD?.couponUsdc ?? 0.5),
      }),
      ...hooks("e", "RCLE", {
        ...ownTerms("e"),
        schedule: gsched,
        principal: usdcUnits(st.offeringE?.principalUsdc ?? 10),
        coupon: usdcUnits(st.offeringE?.couponUsdc ?? 0.5),
      }),
    ]
  : [];
// Smoke reads hold for a fresh deploy and for one that ran the whole cycle
// (A Settled, B Recovered, C Defaulted after the rollback demo): they check the
// wiring and invariants, not a life-cycle stage. A fixed `state == "0"` failed
// once the run was done (FRICTION-LOG item 7).
const VAULT_STATE = { matcher: "matches" as const, value: "^[0-8]$" }; // a known vault state
const ESCROW_RAISE = { matcher: "matches" as const, value: "^\\[1," }; // get_raise: mode 1 = escrow
const isAdmin = { matcher: "contains" as const, value: st.accounts.admin };
const notPaused = "false";
const smoke = (x: "a" | "b" | "c" | "d" | "e") => [
  { contract: `vault_${x}`, method: "state", expect: VAULT_STATE },
  { contract: `vault_${x}`, method: "version", expect: { matcher: "matches" as const, value: "^[123]$" } }, // v1 recorded, v2 deployed, v3 on graph vault_b
  { contract: `vault_${x}`, method: "config", expect: { matcher: "contains" as const, value: st.accounts.trustee } },
  {
    contract: `vault_${x}`,
    method: "links", // (admin, sale, distributor, settlement), in that order
    expect: { matcher: "matches" as const, value: [st.accounts.admin, idOf(`sale_${x}`), idOf("distributor"), idOf(settlementOf(x))].join(".*") },
  },
  { contract: `sale_${x}`, method: "get_raise", expect: ESCROW_RAISE },
  { contract: `sale_${x}`, method: "get_offer", expect: { matcher: "contains" as const, value: idOf(`vault_${x}`) } }, // company = the vault
];
const settlementSmoke = (x: "a" | "b" | "d" | "e") => [
  { contract: `settlement_${x}`, method: "get_admin", expect: isAdmin },
  { contract: `settlement_${x}`, method: "get_paused", expect: notPaused },
];

export default defineConfig({
  project: "radox-credit-lifecycle",
  defaultNetwork: "testnet",
  networks: {
    testnet: {
      rpcUrl: "https://soroban-testnet.stellar.org",
      networkPassphrase: "Test SDF Network ; September 2015",
    },
    ...(ONE_GRAPH
      ? {
          [GRAPH_NETWORK]: {
            rpcUrl: "https://soroban-testnet.stellar.org",
            networkPassphrase: "Test SDF Network ; September 2015",
          },
        }
      : {}),
  },
  contracts: {
    distributor: contract("yield_distributor", { deployArgs: { admin: "${source.address}" } }),
    ...A.contracts,
    ...B.contracts,
    ...(withC ? C : {}),
    ...(withD ? D : {}),
    ...(withE ? E : {}),
  },
  postDeploy: ONE_GRAPH ? graphHooks : [...A.postDeploy, ...B.postDeploy],
  smoke: {
    reads: [
      { contract: "distributor", method: "get_admin", expect: isAdmin },
      { contract: "distributor", method: "get_paused", expect: notPaused },
      ...smoke("a"), ...smoke("b"), ...(withC ? smoke("c") : []),
      ...settlementSmoke("a"), ...settlementSmoke("b"),
      ...(withD ? [...smoke("d"), ...settlementSmoke("d")] : []),
      ...(withE ? [...smoke("e"), ...settlementSmoke("e")] : []),
    ],
  },
});
