//! The four contracts together, as compiled WASM: token_sale, yield_distributor,
//! maturity_settlement and repayment_vault. Build them first with
//! `scripts/build-test-wasms.sh` (the `testing` feature, so the generated USDC
//! SAC is accepted).
//!
//! The vault's own authorization of the USDC transfers that yield_distributor
//! and maturity_settlement make on its behalf is proven in the full-cycle test:
//! there `pay_coupon` (period 0, split given by the admin),
//! `pay_coupon_pro_rata` (period 1, split computed by the vault from the
//! security-token balances it finds through the sale) and `mature` run with
//! only the admin's signature. The
//! other steps, `recover` in the default path among them, run with every
//! signature mocked.

use soroban_sdk::testutils::{Address as _, IssuerFlags, Ledger, MockAuth, MockAuthInvoke};
use soroban_sdk::{token, vec, Address, Env, IntoVal, Vec};

mod sale {
    soroban_sdk::contractimport!(file = "../contracts/token_sale/target-testing/wasm32v1-none/release/token_sale.wasm");
}
mod distributor {
    soroban_sdk::contractimport!(
        file = "../contracts/yield_distributor/target-testing/wasm32v1-none/release/yield_distributor.wasm"
    );
}
mod settlement {
    soroban_sdk::contractimport!(
        file = "../contracts/maturity_settlement/target-testing/wasm32v1-none/release/maturity_settlement.wasm"
    );
}
mod vault {
    soroban_sdk::contractimport!(
        file = "../contracts/repayment_vault/target-testing/wasm32v1-none/release/repayment_vault.wasm"
    );
}

const COUPON: i128 = 100;
const PRINCIPAL: i128 = 1_000;
const DUE0: u32 = 200;
const DUE1: u32 = 300;
const GRACE: u32 = 50;

const FUNDED: u32 = 1;
const REPAYING: u32 = 3;
const MATURED: u32 = 4;
const SETTLED: u32 = 5;
const DEFAULTED: u32 = 6;
const RECOVERED: u32 = 7;

struct World<'a> {
    e: Env,
    admin: Address,
    treasury: Address,
    borrower: Address,
    inv1: Address,
    inv2: Address,
    usdc: token::Client<'a>,
    usdc_admin: token::StellarAssetClient<'a>,
    sec: token::Client<'a>,
    sale: sale::Client<'a>,
    settlement: settlement::Client<'a>,
    vault: vault::Client<'a>,
}

/// Deploys and wires the four contracts in the same order as
/// caatinga.config.ts (deploy graph, then postDeploy), then runs the raise to
/// a close: investors buy 600 + 400, the sale closes into the vault, both
/// claim their tokens, and the vault syncs to Funded.
fn funded_offering<'a>() -> World<'a> {
    let e = Env::default();
    e.mock_all_auths_allowing_non_root_auth();
    e.cost_estimate().budget().reset_unlimited();
    e.ledger().set_sequence_number(100);

    let admin = Address::generate(&e); // platform admin and security-token issuer
    let treasury = Address::generate(&e);
    let trustee = Address::generate(&e);
    let borrower = Address::generate(&e);
    let inv1 = Address::generate(&e);
    let inv2 = Address::generate(&e);

    let usdc_sac = e.register_stellar_asset_contract_v2(Address::generate(&e));
    let usdc = token::Client::new(&e, &usdc_sac.address());
    let usdc_admin = token::StellarAssetClient::new(&e, &usdc_sac.address());

    // Security token with clawback, set before any balance exists.
    let sec_sac = e.register_stellar_asset_contract_v2(admin.clone());
    sec_sac.issuer().set_flag(IssuerFlags::RevocableFlag);
    sec_sac.issuer().set_flag(IssuerFlags::ClawbackEnabledFlag);
    let sec = token::Client::new(&e, &sec_sac.address());
    let sec_admin = token::StellarAssetClient::new(&e, &sec_sac.address());

    // Deploy graph: sale, distributor, settlement, then the vault that depends on all three.
    let sale_id = e.register(sale::WASM, ());
    let dist_id = e.register(distributor::WASM, (&admin,));
    let settle_id = e.register(settlement::WASM, ());
    let vault_id = e.register(vault::WASM, (&admin, &sale_id, &dist_id, &settle_id));
    let sale = sale::Client::new(&e, &sale_id);
    let settlement = settlement::Client::new(&e, &settle_id);
    let vault = vault::Client::new(&e, &vault_id);

    // postDeploy wiring.
    settlement.initialize(&admin, &usdc.address, &sec.address, &treasury, &500);
    sale.create(
        &admin, &admin, &sec.address, &usdc.address, &treasury, &vault_id, &0, &1, &1, &1_000, &0, &0, &1,
    );
    vault.configure(&trustee, &borrower, &usdc.address, &COUPON, &vec![&e, DUE0, DUE1], &GRACE, &PRINCIPAL);

    // Raise.
    sec_admin.mint(&sale_id, &PRINCIPAL);
    sale.set_active(&true);
    usdc_admin.mint(&inv1, &600);
    usdc_admin.mint(&inv2, &400);
    sale.trade(&inv1, &600);
    sale.trade(&inv2, &400);
    sale.close();
    sale.claim_tokens(&inv1);
    sale.claim_tokens(&inv2);
    assert_eq!(usdc.balance(&vault_id), PRINCIPAL);
    assert_eq!(sec.balance(&inv1), 600);
    assert_eq!(vault.sync_raise(), FUNDED);

    World { e, admin, treasury, borrower, inv1, inv2, usdc, usdc_admin, sec, sale, settlement, vault }
}

fn admin_only<'a>(w: &'a World, fn_name: &'a str, args: soroban_sdk::Vec<soroban_sdk::Val>) -> [MockAuth<'a>; 1] {
    [MockAuth {
        address: &w.admin,
        invoke: Box::leak(Box::new(MockAuthInvoke { contract: &w.vault.address, fn_name, args, sub_invokes: &[] })),
    }]
}

fn holders(w: &World) -> (Vec<Address>, Vec<i128>) {
    (vec![&w.e, w.inv1.clone(), w.inv2.clone()], vec![&w.e, 60i128, 40i128])
}

#[test]
fn full_lifecycle_raise_coupons_maturity_settlement() {
    let w = funded_offering();
    let e = &w.e;
    let (r, a) = holders(&w);

    w.vault.disburse(&PRINCIPAL);
    assert_eq!(w.usdc.balance(&w.borrower), PRINCIPAL);

    // Period 0.
    w.vault.pay_in(&0, &COUPON);
    e.ledger().set_sequence_number(DUE0);
    let auth = admin_only(&w, "pay_coupon", (0u32, r.clone(), a.clone(), w.treasury.clone(), 0i128).into_val(e));
    e.mock_auths(&auth);
    w.vault.pay_coupon(&0, &r, &a, &w.treasury, &0);
    assert_eq!(w.vault.state(), REPAYING);

    // Period 1 = maturity: coupon plus principal.
    e.mock_all_auths_allowing_non_root_auth();
    w.usdc_admin.mint(&w.borrower, &(2 * COUPON)); // the borrower earned the coupons elsewhere
    w.vault.pay_in(&1, &(COUPON + PRINCIPAL));
    e.ledger().set_sequence_number(DUE1);
    // v3 path: the vault reads the real sale's offer for the security token
    // and computes the 60/40 split from the holders' balances itself.
    let auth = admin_only(&w, "pay_coupon_pro_rata", (1u32, r.clone(), w.treasury.clone(), 0i128).into_val(e));
    e.mock_auths(&auth);
    w.vault.pay_coupon_pro_rata(&1, &r, &w.treasury, &0);

    let auth = admin_only(&w, "mature", (PRINCIPAL,).into_val(e));
    e.mock_auths(&auth);
    w.vault.mature(&PRINCIPAL);
    assert_eq!(w.vault.state(), MATURED);
    assert_eq!(w.settlement.get_balance(), PRINCIPAL);

    // maturity_settlement pays principal and burns the tokens.
    e.mock_all_auths_allowing_non_root_auth();
    let items = vec![
        e,
        settlement::SettleItem { investor: w.inv1.clone(), payout: 600 },
        settlement::SettleItem { investor: w.inv2.clone(), payout: 400 },
    ];
    w.settlement.settle_batch(&items, &0);
    w.vault.mark_settled();
    assert_eq!(w.vault.state(), SETTLED);

    // Each holder: 2 coupons + principal back; tokens burned; vault empty.
    assert_eq!(w.usdc.balance(&w.inv1), 60 + 60 + 600);
    assert_eq!(w.usdc.balance(&w.inv2), 40 + 40 + 400);
    assert_eq!(w.sec.balance(&w.inv1), 0);
    assert_eq!(w.sec.balance(&w.inv2), 0);
    assert_eq!(w.usdc.balance(&w.vault.address), 0);
    assert_eq!(w.settlement.get_balance(), 0);
    let _ = &w.sale;
}

#[test]
fn default_path_trustee_recovers_reserve_pro_rata() {
    let w = funded_offering();
    let e = &w.e;

    // Trustee keeps 100 as reserve; the borrower never pays period 0.
    w.vault.disburse(&900);
    e.ledger().set_sequence_number(DUE0 + GRACE + 1);
    w.vault.declare_default(&0);
    assert_eq!(w.vault.state(), DEFAULTED);
    let (r, a) = holders(&w);
    assert!(w.vault.try_pay_coupon(&0, &r, &a, &w.treasury, &0).is_err());

    assert_eq!(w.vault.recover(), 100);
    assert_eq!(w.vault.state(), RECOVERED);
    assert_eq!(w.settlement.get_balance(), 100);

    // Pro rata to holdings (600/400), tokens burned.
    let items = vec![
        e,
        settlement::SettleItem { investor: w.inv1.clone(), payout: 60 },
        settlement::SettleItem { investor: w.inv2.clone(), payout: 40 },
    ];
    w.settlement.settle_batch(&items, &0);
    assert_eq!(w.usdc.balance(&w.inv1), 60);
    assert_eq!(w.usdc.balance(&w.inv2), 40);
    assert_eq!(w.sec.balance(&w.inv1), 0);
    assert_eq!(w.settlement.get_balance(), 0);
}
