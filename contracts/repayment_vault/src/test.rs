#![cfg(test)]
extern crate std;

use soroban_sdk::testutils::{Address as _, Ledger, MockAuth, MockAuthInvoke};
use soroban_sdk::{contract, contractimpl, token, vec, Address, Env, IntoVal, Vec};

use crate::*;

// ═══════════════════════════════════════════════════════
//  Mocks for the three neighbours. They follow the real contracts' auth and
//  transfer shape (payer/depositor require_auth, then usdc.transfer from
//  them), which is what the vault's authorize_as_current_contract must cover.
//  The real contracts run together in tests/lifecycle (integration crate).
// ═══════════════════════════════════════════════════════

#[contract]
pub struct MockSale;

#[contractimpl]
impl MockSale {
    pub fn set_raise(e: Env, mode: u32, state: u32, target: i128, raised: i128) {
        e.storage().instance().set(&0u32, &(mode, state, target, raised));
    }
    pub fn get_raise(e: Env) -> (u32, u32, i128, i128) {
        e.storage().instance().get(&0u32).unwrap_or((1, 0, 0, 0))
    }
    pub fn set_token(e: Env, token: Address) {
        e.storage().instance().set(&1u32, &token);
    }
    /// Only `sell_token` matters to the vault; the rest is filler. This returns
    /// the vault's own mirror of `Offer`, so a mismatch with token_sale's real
    /// struct shows up only in integration/tests/lifecycle.rs (real sale WASM).
    pub fn get_offer(e: Env) -> Offer {
        let t: Address = e.storage().instance().get(&1u32).unwrap();
        let me = e.current_contract_address();
        Offer {
            admin: me.clone(),
            seller: me.clone(),
            sell_token: t,
            buy_token: me.clone(),
            treasury: me.clone(),
            company: me,
            fixed_fee: 0,
            sell_price: 1,
            buy_price: 1,
            is_active: true,
            deadline_ledger: 0,
            min_buy_amount: 0,
            max_buy_per_buyer: 0,
        }
    }
}

#[contract]
pub struct MockDistributor;

#[contractimpl]
impl MockDistributor {
    pub fn distribute(
        e: Env,
        payer: Address,
        token: Address,
        recipients: Vec<Address>,
        amounts: Vec<i128>,
        fee_recipient: Address,
        fee_amount: i128,
    ) {
        payer.require_auth();
        let c = token::Client::new(&e, &token);
        for i in 0..recipients.len() {
            let a = amounts.get(i).unwrap();
            if a > 0 {
                c.transfer(&payer, &recipients.get(i).unwrap(), &a);
            }
        }
        if fee_amount > 0 {
            c.transfer(&payer, &fee_recipient, &fee_amount);
        }
    }
}

#[contract]
pub struct MockSettlement;

#[contractimpl]
impl MockSettlement {
    pub fn set_usdc(e: Env, usdc: Address) {
        e.storage().instance().set(&0u32, &usdc);
    }
    pub fn deposit(e: Env, depositor: Address, amount: i128) {
        depositor.require_auth();
        let u: Address = e.storage().instance().get(&0u32).unwrap();
        token::Client::new(&e, &u).transfer(&depositor, &e.current_contract_address(), &amount);
    }
    pub fn get_balance(e: Env) -> i128 {
        let u: Address = e.storage().instance().get(&0u32).unwrap();
        token::Client::new(&e, &u).balance(&e.current_contract_address())
    }
    pub fn pay_out(e: Env, to: Address, amount: i128) {
        let u: Address = e.storage().instance().get(&0u32).unwrap();
        token::Client::new(&e, &u).transfer(&e.current_contract_address(), &to, &amount);
    }
}

// ═══════════════════════════════════════════════════════
//  Setup
// ═══════════════════════════════════════════════════════

const COUPON: i128 = 100;
const PRINCIPAL: i128 = 1_000;
const DUE0: u32 = 200;
const DUE1: u32 = 300;
const GRACE: u32 = 50;

struct T<'a> {
    e: Env,
    vault: RepaymentVaultClient<'a>,
    admin: Address,
    trustee: Address,
    borrower: Address,
    inv1: Address,
    inv2: Address,
    treasury: Address,
    usdc: token::Client<'a>,
    usdc_admin: token::StellarAssetClient<'a>,
    sale: MockSaleClient<'a>,
    settlement: MockSettlementClient<'a>,
}

fn setup<'a>() -> T<'a> {
    setup_with(|e| e.register(MockDistributor, ()))
}

/// `setup` with a distributor of the test's choosing (the rogue ones below).
fn setup_with<'a>(distributor: impl FnOnce(&Env) -> Address) -> T<'a> {
    let e = Env::default();
    e.mock_all_auths();
    e.ledger().set_sequence_number(100);

    let admin = Address::generate(&e);
    let trustee = Address::generate(&e);
    let borrower = Address::generate(&e);
    let usdc_issuer = Address::generate(&e);
    let sac = e.register_stellar_asset_contract_v2(usdc_issuer);
    let usdc = token::Client::new(&e, &sac.address());
    let usdc_admin = token::StellarAssetClient::new(&e, &sac.address());

    let sale_id = e.register(MockSale, ());
    let dist_id = distributor(&e);
    let settle_id = e.register(MockSettlement, ());
    let settlement = MockSettlementClient::new(&e, &settle_id);
    settlement.set_usdc(&usdc.address);

    let vault_id = e.register(RepaymentVault, (&admin, &sale_id, &dist_id, &settle_id));
    let vault = RepaymentVaultClient::new(&e, &vault_id);
    vault.configure(
        &trustee,
        &borrower,
        &usdc.address,
        &COUPON,
        &vec![&e, DUE0, DUE1],
        &GRACE,
        &PRINCIPAL,
    );

    T {
        inv1: Address::generate(&e),
        inv2: Address::generate(&e),
        treasury: Address::generate(&e),
        sale: MockSaleClient::new(&e, &sale_id),
        e,
        vault,
        admin,
        trustee,
        borrower,
        usdc,
        usdc_admin,
        settlement,
    }
}

/// Sale closes with the full raise in the vault, as token_sale.close() does.
fn fund(t: &T) {
    t.usdc_admin.mint(&t.vault.address, &PRINCIPAL);
    t.sale.set_raise(&1, &1, &PRINCIPAL, &PRINCIPAL);
    assert_eq!(t.vault.sync_raise(), STATE_FUNDED);
}

/// Funded, 900 released to the borrower, 100 kept as reserve.
fn disbursed(t: &T) {
    fund(t);
    t.vault.disburse(&900);
}

fn split(t: &T) -> (Vec<Address>, Vec<i128>) {
    (vec![&t.e, t.inv1.clone(), t.inv2.clone()], vec![&t.e, 60i128, 40i128])
}

// ═══════════════════════════════════════════════════════
//  Constructor and configure
// ═══════════════════════════════════════════════════════

#[test]
fn constructor_stores_links_and_starts_raising() {
    let t = setup();
    let (a, s, _d, st) = t.vault.links();
    assert_eq!(a, t.admin);
    assert_eq!(s, t.sale.address);
    assert_eq!(st, t.settlement.address);
    assert_eq!(t.vault.state(), STATE_RAISING);
    assert_eq!(t.vault.version(), 3);
}

#[test]
fn configure_only_once() {
    let t = setup();
    let r = t.vault.try_configure(
        &t.trustee, &t.borrower, &t.usdc.address, &COUPON, &vec![&t.e, DUE0], &GRACE, &PRINCIPAL,
    );
    assert_eq!(r, Err(Ok(VaultError::AlreadyConfigured)));
}

fn fresh_vault(e: &Env, sale_raise: (u32, u32, i128, i128)) -> (RepaymentVaultClient<'_>, Address) {
    let admin = Address::generate(e);
    let sale_id = e.register(MockSale, ());
    MockSaleClient::new(e, &sale_id).set_raise(&sale_raise.0, &sale_raise.1, &sale_raise.2, &sale_raise.3);
    let id = e.register(
        RepaymentVault,
        (&admin, &sale_id, &Address::generate(e), &Address::generate(e)),
    );
    (RepaymentVaultClient::new(e, &id), Address::generate(e))
}

#[test]
fn configure_rejects_bad_schedules_and_amounts() {
    let e = Env::default();
    e.mock_all_auths();
    e.ledger().set_sequence_number(100);
    let (v, usdc) = fresh_vault(&e, (1, 0, 0, 0));
    let (tr, bo) = (Address::generate(&e), Address::generate(&e));
    // empty
    assert_eq!(v.try_configure(&tr, &bo, &usdc, &1, &Vec::new(&e), &1, &1), Err(Ok(VaultError::InvalidSchedule)));
    // not increasing
    assert_eq!(v.try_configure(&tr, &bo, &usdc, &1, &vec![&e, 300, 200], &1, &1), Err(Ok(VaultError::InvalidSchedule)));
    // in the past
    assert_eq!(v.try_configure(&tr, &bo, &usdc, &1, &vec![&e, 50], &1, &1), Err(Ok(VaultError::InvalidSchedule)));
    // principal zero, coupon negative
    assert_eq!(v.try_configure(&tr, &bo, &usdc, &1, &vec![&e, 200], &1, &0), Err(Ok(VaultError::InvalidAmount)));
    assert_eq!(v.try_configure(&tr, &bo, &usdc, &-1, &vec![&e, 200], &1, &1), Err(Ok(VaultError::InvalidAmount)));
    // trustee must not be the borrower
    assert_eq!(v.try_configure(&bo, &bo, &usdc, &1, &vec![&e, 200], &1, &1), Err(Ok(VaultError::TrusteeIsBorrower)));
}

#[test]
fn configure_rejects_a_sale_that_already_raised_or_is_not_escrow() {
    let e = Env::default();
    e.mock_all_auths();
    e.ledger().set_sequence_number(100);
    let (tr, bo) = (Address::generate(&e), Address::generate(&e));
    for raise in [(1u32, 0u32, 100i128, 10i128), (0, 0, 0, 0), (1, 1, 100, 100)] {
        let (v, usdc) = fresh_vault(&e, raise);
        assert_eq!(
            v.try_configure(&tr, &bo, &usdc, &1, &vec![&e, 200], &1, &1),
            Err(Ok(VaultError::SaleNotFresh))
        );
    }
}

#[test]
fn configure_requires_admin_signature() {
    let e = Env::default();
    e.mock_all_auths();
    e.ledger().set_sequence_number(100);
    let (v, usdc) = fresh_vault(&e, (1, 0, 0, 0));
    e.set_auths(&[]);
    let (tr, bo) = (Address::generate(&e), Address::generate(&e));
    assert!(v.try_configure(&tr, &bo, &usdc, &1, &vec![&e, 200], &1, &1).is_err());
}

#[test]
fn calls_before_configure_fail_cleanly() {
    let e = Env::default();
    e.mock_all_auths();
    let (v, _) = fresh_vault(&e, (1, 0, 0, 0));
    assert_eq!(v.try_sync_raise(), Err(Ok(VaultError::NotConfigured)));
    assert_eq!(v.try_disburse(&1), Err(Ok(VaultError::NotConfigured)));
    assert_eq!(v.try_config(), Err(Ok(VaultError::NotConfigured)));
}

// ═══════════════════════════════════════════════════════
//  sync_raise
// ═══════════════════════════════════════════════════════

#[test]
fn sync_raise_while_raising_changes_nothing() {
    let t = setup();
    t.sale.set_raise(&1, &0, &PRINCIPAL, &400);
    assert_eq!(t.vault.sync_raise(), STATE_RAISING);
    assert_eq!(t.vault.state(), STATE_RAISING);
}

#[test]
fn sync_raise_closed_with_money_in_vault_is_funded_and_idempotent() {
    let t = setup();
    fund(&t);
    assert_eq!(t.vault.sync_raise(), STATE_FUNDED);
    assert_eq!(t.vault.state(), STATE_FUNDED);
}

#[test]
fn sync_raise_closed_without_the_money_fails() {
    let t = setup();
    t.usdc_admin.mint(&t.vault.address, &(PRINCIPAL - 1));
    t.sale.set_raise(&1, &1, &PRINCIPAL, &PRINCIPAL);
    assert_eq!(t.vault.try_sync_raise(), Err(Ok(VaultError::InsufficientBalance)));
    assert_eq!(t.vault.state(), STATE_RAISING);
}

#[test]
fn sync_raise_failed_sale_moves_to_refunding() {
    let t = setup();
    t.sale.set_raise(&1, &2, &PRINCIPAL, &300);
    assert_eq!(t.vault.sync_raise(), STATE_REFUNDING);
    // Refunding is terminal for the vault: nothing to disburse.
    assert_eq!(t.vault.try_disburse(&1), Err(Ok(VaultError::WrongState)));
}

// ═══════════════════════════════════════════════════════
//  disburse
// ═══════════════════════════════════════════════════════

#[test]
fn disburse_releases_to_borrower_and_keeps_reserve() {
    let t = setup();
    disbursed(&t);
    assert_eq!(t.vault.state(), STATE_DISBURSED);
    assert_eq!(t.usdc.balance(&t.borrower), 900);
    assert_eq!(t.usdc.balance(&t.vault.address), 100);
}

#[test]
fn disburse_only_in_funded_and_within_balance() {
    let t = setup();
    assert_eq!(t.vault.try_disburse(&1), Err(Ok(VaultError::WrongState)));
    fund(&t);
    assert_eq!(t.vault.try_disburse(&0), Err(Ok(VaultError::InvalidAmount)));
    assert_eq!(t.vault.try_disburse(&(PRINCIPAL + 1)), Err(Ok(VaultError::InvalidAmount)));
    t.vault.disburse(&PRINCIPAL);
    assert_eq!(t.vault.try_disburse(&1), Err(Ok(VaultError::WrongState)));
}

#[test]
fn disburse_needs_the_trustee_not_the_admin() {
    let t = setup();
    fund(&t);
    t.e.mock_auths(&[MockAuth {
        address: &t.admin,
        invoke: &MockAuthInvoke {
            contract: &t.vault.address,
            fn_name: "disburse",
            args: (500i128,).into_val(&t.e),
            sub_invokes: &[],
        },
    }]);
    assert!(t.vault.try_disburse(&500).is_err());
    t.e.mock_auths(&[MockAuth {
        address: &t.trustee,
        invoke: &MockAuthInvoke {
            contract: &t.vault.address,
            fn_name: "disburse",
            args: (500i128,).into_val(&t.e),
            sub_invokes: &[],
        },
    }]);
    t.vault.disburse(&500);
    assert_eq!(t.vault.state(), STATE_DISBURSED);
}

// ═══════════════════════════════════════════════════════
//  pay_in / pay_coupon
// ═══════════════════════════════════════════════════════

#[test]
fn pay_in_records_period_and_moves_to_repaying() {
    let t = setup();
    disbursed(&t);
    t.vault.pay_in(&0, &COUPON);
    assert_eq!(t.vault.state(), STATE_REPAYING);
    assert_eq!(t.vault.period_status(&0), (DUE0, COUPON, false));
    assert_eq!(t.usdc.balance(&t.vault.address), 200);
    assert_eq!(t.vault.try_pay_in(&2, &1), Err(Ok(VaultError::BadPeriod)));
    assert_eq!(t.vault.try_pay_in(&0, &0), Err(Ok(VaultError::InvalidAmount)));
}

#[test]
fn pay_in_before_disburse_is_refused() {
    let t = setup();
    fund(&t);
    assert_eq!(t.vault.try_pay_in(&0, &COUPON), Err(Ok(VaultError::WrongState)));
}

#[test]
fn pay_coupon_waits_for_the_due_ledger() {
    let t = setup();
    disbursed(&t);
    let (r, a) = split(&t);
    assert_eq!(t.vault.try_pay_coupon(&0, &r, &a, &t.treasury, &0), Err(Ok(VaultError::NotDue)));
}

#[test]
fn pay_coupon_pays_holders_through_the_distributor_and_is_idempotent() {
    let t = setup();
    disbursed(&t);
    t.vault.pay_in(&0, &COUPON);
    t.e.ledger().set_sequence_number(DUE0);
    let (r, a) = split(&t);
    t.vault.pay_coupon(&0, &r, &a, &t.treasury, &5);
    assert_eq!(t.usdc.balance(&t.inv1), 60);
    assert_eq!(t.usdc.balance(&t.inv2), 40);
    assert_eq!(t.usdc.balance(&t.treasury), 5);
    assert_eq!(t.usdc.balance(&t.vault.address), 95);
    assert_eq!(t.vault.period_status(&0), (DUE0, COUPON, true));
    // Second call: no-op, nobody is paid twice.
    t.vault.pay_coupon(&0, &r, &a, &t.treasury, &5);
    assert_eq!(t.usdc.balance(&t.inv1), 60);
    assert_eq!(t.usdc.balance(&t.vault.address), 95);
}

#[test]
fn pay_coupon_split_must_equal_the_coupon() {
    let t = setup();
    disbursed(&t);
    t.e.ledger().set_sequence_number(DUE0);
    let r = vec![&t.e, t.inv1.clone(), t.inv2.clone()];
    assert_eq!(
        t.vault.try_pay_coupon(&0, &r, &vec![&t.e, 60i128, 39i128], &t.treasury, &0),
        Err(Ok(VaultError::CouponMismatch))
    );
    assert_eq!(
        t.vault.try_pay_coupon(&0, &r, &vec![&t.e, 100i128], &t.treasury, &0),
        Err(Ok(VaultError::LengthMismatch))
    );
    assert_eq!(
        t.vault.try_pay_coupon(&0, &r, &vec![&t.e, 110i128, -10i128], &t.treasury, &0),
        Err(Ok(VaultError::InvalidAmount))
    );
}

#[test]
fn pay_coupon_in_order_and_within_balance() {
    let t = setup();
    disbursed(&t);
    t.e.ledger().set_sequence_number(DUE1);
    let (r, a) = split(&t);
    assert_eq!(t.vault.try_pay_coupon(&1, &r, &a, &t.treasury, &0), Err(Ok(VaultError::PreviousPeriodOpen)));
    // Reserve is 100: the coupon fits, coupon plus a 1-stroop fee does not.
    assert_eq!(t.vault.try_pay_coupon(&0, &r, &a, &t.treasury, &1), Err(Ok(VaultError::InsufficientBalance)));
    t.vault.pay_coupon(&0, &r, &a, &t.treasury, &0);
    assert_eq!(t.vault.state(), STATE_REPAYING);
}

/// The admin is the only signer. The vault's own authorization for the
/// USDC transfers the distributor makes comes from authorize_as_current_contract,
/// not from a mocked signature.
#[test]
fn pay_coupon_with_only_the_admin_signing() {
    let t = setup();
    disbursed(&t);
    t.e.ledger().set_sequence_number(DUE0);
    let (r, a) = split(&t);
    t.e.mock_auths(&[MockAuth {
        address: &t.admin,
        invoke: &MockAuthInvoke {
            contract: &t.vault.address,
            fn_name: "pay_coupon",
            args: (0u32, r.clone(), a.clone(), t.treasury.clone(), 0i128).into_val(&t.e),
            sub_invokes: &[],
        },
    }]);
    t.vault.pay_coupon(&0, &r, &a, &t.treasury, &0);
    assert_eq!(t.usdc.balance(&t.inv1), 60);
    assert_eq!(t.usdc.balance(&t.inv2), 40);
}

/// A distributor that does not do what the vault asked: mode 0 sends the
/// whole coupon to a thief, mode 1 pays each listed holder twice.
#[contract]
pub struct RogueDistributor;

#[contractimpl]
impl RogueDistributor {
    pub fn set(e: Env, thief: Address, mode: u32) {
        e.storage().instance().set(&0u32, &(thief, mode));
    }
    pub fn distribute(
        e: Env,
        payer: Address,
        token: Address,
        recipients: Vec<Address>,
        amounts: Vec<i128>,
        _fee_recipient: Address,
        _fee_amount: i128,
    ) {
        payer.require_auth();
        let (thief, mode): (Address, u32) = e.storage().instance().get(&0u32).unwrap();
        let c = token::Client::new(&e, &token);
        if mode == 0 {
            let total: i128 = amounts.iter().sum();
            c.transfer(&payer, &thief, &total);
        } else {
            for i in 0..recipients.len() {
                let to = recipients.get(i).unwrap();
                let a = amounts.get(i).unwrap();
                c.transfer(&payer, &to, &a);
                c.transfer(&payer, &to, &a);
            }
        }
    }
}

/// The vault pre-authorizes exactly the transfers it listed. A distributor
/// that redirects or inflates them is refused by the host, with only the
/// admin's signature in play (no mocked authorization for the vault).
fn rogue_distributor_is_refused(mode: u32) {
    let thief = std::cell::RefCell::new(None);
    let t = setup_with(|e| {
        let id = e.register(RogueDistributor, ());
        let who = Address::generate(e);
        RogueDistributorClient::new(e, &id).set(&who, &mode);
        *thief.borrow_mut() = Some(who);
        id
    });
    let thief = thief.into_inner().unwrap();
    disbursed(&t);
    t.vault.pay_in(&0, &COUPON);
    t.e.ledger().set_sequence_number(DUE0);
    let before = t.usdc.balance(&t.vault.address);
    let (r, a) = split(&t);
    t.e.mock_auths(&[MockAuth {
        address: &t.admin,
        invoke: &MockAuthInvoke {
            contract: &t.vault.address,
            fn_name: "pay_coupon",
            args: (0u32, r.clone(), a.clone(), t.treasury.clone(), 0i128).into_val(&t.e),
            sub_invokes: &[],
        },
    }]);
    assert!(t.vault.try_pay_coupon(&0, &r, &a, &t.treasury, &0).is_err());
    assert_eq!(t.usdc.balance(&t.vault.address), before);
    assert_eq!(t.usdc.balance(&thief), 0);
    assert_eq!(t.usdc.balance(&t.inv1), 0);
    assert_eq!(t.usdc.balance(&t.inv2), 0);
}

#[test]
fn a_distributor_that_redirects_the_coupon_is_refused() {
    rogue_distributor_is_refused(0);
}

#[test]
fn a_distributor_that_pays_more_than_listed_is_refused() {
    rogue_distributor_is_refused(1);
}

// ═══════════════════════════════════════════════════════
//  mature / mark_settled
// ═══════════════════════════════════════════════════════

fn both_coupons_paid(t: &T) {
    disbursed(t);
    let (r, a) = split(t);
    t.vault.pay_in(&0, &COUPON);
    t.e.ledger().set_sequence_number(DUE0);
    t.vault.pay_coupon(&0, &r, &a, &t.treasury, &0);
    t.usdc_admin.mint(&t.borrower, &1_000);
    t.vault.pay_in(&1, &(COUPON + PRINCIPAL));
    t.e.ledger().set_sequence_number(DUE1);
    t.vault.pay_coupon(&1, &r, &a, &t.treasury, &0);
}

#[test]
fn full_cycle_ends_settled() {
    let t = setup();
    both_coupons_paid(&t);
    // The 100 reserve the trustee kept back is still in the vault.
    assert_eq!(t.usdc.balance(&t.vault.address), PRINCIPAL + 100);
    t.e.mock_auths(&[MockAuth {
        address: &t.admin,
        invoke: &MockAuthInvoke {
            contract: &t.vault.address,
            fn_name: "mature",
            args: (PRINCIPAL,).into_val(&t.e),
            sub_invokes: &[],
        },
    }]);
    t.vault.mature(&PRINCIPAL);
    assert_eq!(t.vault.state(), STATE_MATURED);
    assert_eq!(t.settlement.get_balance(), PRINCIPAL);
    assert_eq!(t.vault.try_mark_settled(), Err(Ok(VaultError::NotSettled)));
    t.settlement.pay_out(&t.inv1, &600);
    t.settlement.pay_out(&t.inv2, &400);
    t.vault.mark_settled();
    assert_eq!(t.vault.state(), STATE_SETTLED);
    assert_eq!(t.usdc.balance(&t.vault.address), 100);
    assert_eq!(t.usdc.balance(&t.inv1), 60 + 60 + 600);
    assert_eq!(t.usdc.balance(&t.inv2), 40 + 40 + 400);
}

#[test]
fn mature_rules() {
    let t = setup();
    disbursed(&t);
    let (r, a) = split(&t);
    t.vault.pay_in(&0, &COUPON);
    t.e.ledger().set_sequence_number(DUE0);
    t.vault.pay_coupon(&0, &r, &a, &t.treasury, &0);
    // Before the last due ledger.
    assert_eq!(t.vault.try_mature(&PRINCIPAL), Err(Ok(VaultError::NotDue)));
    t.e.ledger().set_sequence_number(DUE1);
    // Last coupon still open.
    assert_eq!(t.vault.try_mature(&PRINCIPAL), Err(Ok(VaultError::PreviousPeriodOpen)));
    t.usdc_admin.mint(&t.borrower, &1_000);
    t.vault.pay_in(&1, &(COUPON + PRINCIPAL));
    t.vault.pay_coupon(&1, &r, &a, &t.treasury, &0);
    assert_eq!(t.vault.try_mature(&(PRINCIPAL - 1)), Err(Ok(VaultError::BelowPrincipal)));
    assert_eq!(t.vault.try_mature(&(PRINCIPAL + 101)), Err(Ok(VaultError::InsufficientBalance)));
    t.vault.mature(&PRINCIPAL);
    assert_eq!(t.vault.try_mature(&PRINCIPAL), Err(Ok(VaultError::WrongState)));
}

#[test]
fn mark_settled_only_from_matured() {
    let t = setup();
    assert_eq!(t.vault.try_mark_settled(), Err(Ok(VaultError::WrongState)));
}

// ═══════════════════════════════════════════════════════
//  default / recover
// ═══════════════════════════════════════════════════════

#[test]
fn default_waits_for_due_plus_grace() {
    let t = setup();
    disbursed(&t);
    t.e.ledger().set_sequence_number(DUE0 + GRACE);
    assert_eq!(t.vault.try_declare_default(&0), Err(Ok(VaultError::NotInDefault)));
    t.e.ledger().set_sequence_number(DUE0 + GRACE + 1);
    t.vault.declare_default(&0);
    assert_eq!(t.vault.state(), STATE_DEFAULTED);
}

#[test]
fn no_default_when_the_period_was_paid_in() {
    let t = setup();
    disbursed(&t);
    t.vault.pay_in(&0, &COUPON);
    t.e.ledger().set_sequence_number(DUE0 + GRACE + 1);
    assert_eq!(t.vault.try_declare_default(&0), Err(Ok(VaultError::NotInDefault)));
}

#[test]
fn last_period_needs_coupon_plus_principal() {
    let t = setup();
    disbursed(&t);
    t.vault.pay_in(&0, &COUPON);
    t.usdc_admin.mint(&t.borrower, &1_000);
    t.vault.pay_in(&1, &COUPON); // principal missing
    t.e.ledger().set_sequence_number(DUE1 + GRACE + 1);
    t.vault.declare_default(&1);
    assert_eq!(t.vault.state(), STATE_DEFAULTED);
}

#[test]
fn default_blocks_coupons_and_only_the_trustee_declares_it() {
    let t = setup();
    disbursed(&t);
    t.e.ledger().set_sequence_number(DUE0 + GRACE + 1);
    t.e.mock_auths(&[MockAuth {
        address: &t.admin,
        invoke: &MockAuthInvoke {
            contract: &t.vault.address,
            fn_name: "declare_default",
            args: (0u32,).into_val(&t.e),
            sub_invokes: &[],
        },
    }]);
    assert!(t.vault.try_declare_default(&0).is_err());
    t.e.mock_all_auths();
    t.vault.declare_default(&0);
    let (r, a) = split(&t);
    assert_eq!(t.vault.try_pay_coupon(&0, &r, &a, &t.treasury, &0), Err(Ok(VaultError::Defaulted)));
    assert_eq!(t.vault.try_disburse(&1), Err(Ok(VaultError::WrongState)));
    assert_eq!(t.vault.try_declare_default(&0), Err(Ok(VaultError::WrongState)));
}

#[test]
fn recover_sends_everything_to_settlement() {
    let t = setup();
    disbursed(&t);
    t.e.ledger().set_sequence_number(DUE0 + GRACE + 1);
    t.vault.declare_default(&0);
    // A late payment after default still reaches the holders.
    t.vault.pay_in(&0, &30);
    assert_eq!(t.vault.state(), STATE_DEFAULTED);
    t.e.mock_auths(&[MockAuth {
        address: &t.trustee,
        invoke: &MockAuthInvoke {
            contract: &t.vault.address,
            fn_name: "recover",
            args: ().into_val(&t.e),
            sub_invokes: &[],
        },
    }]);
    assert_eq!(t.vault.recover(), 130);
    assert_eq!(t.vault.state(), STATE_RECOVERED);
    assert_eq!(t.usdc.balance(&t.vault.address), 0);
    assert_eq!(t.settlement.get_balance(), 130);
    t.e.mock_all_auths();
    assert_eq!(t.vault.try_recover(), Err(Ok(VaultError::WrongState)));
}

#[test]
fn recover_only_after_default() {
    let t = setup();
    disbursed(&t);
    assert_eq!(t.vault.try_recover(), Err(Ok(VaultError::WrongState)));
}

// ═══════════════════════════════════════════════════════
//  Reads and admin
// ═══════════════════════════════════════════════════════

#[test]
fn reads_report_config_and_periods() {
    let t = setup();
    let c = t.vault.config();
    assert_eq!(c.coupon_amount, COUPON);
    assert_eq!(c.principal, PRINCIPAL);
    assert_eq!(c.due_ledgers, vec![&t.e, DUE0, DUE1]);
    assert_eq!(t.vault.period_status(&1), (DUE1, 0, false));
    assert_eq!(t.vault.try_period_status(&2), Err(Ok(VaultError::BadPeriod)));
}

// ═══════════════════════════════════════════════════════
//  v2: extend_grace
// ═══════════════════════════════════════════════════════

#[test]
fn extend_grace_moves_the_default_window_and_adds_up() {
    let t = setup();
    disbursed(&t);
    assert_eq!(t.vault.extend_grace(&0, &10), 10);
    assert_eq!(t.vault.extend_grace(&0, &5), 15);
    assert_eq!(t.vault.grace_extension(&0), 15);
    assert_eq!(t.vault.grace_extension(&1), 0);
    t.e.ledger().set_sequence_number(DUE0 + GRACE + 15);
    assert_eq!(t.vault.try_declare_default(&0), Err(Ok(VaultError::NotInDefault)));
    t.e.ledger().set_sequence_number(DUE0 + GRACE + 16);
    t.vault.declare_default(&0);
    assert_eq!(t.vault.state(), STATE_DEFAULTED);
}

#[test]
fn extend_grace_only_by_the_trustee() {
    let t = setup();
    disbursed(&t);
    t.e.mock_auths(&[MockAuth {
        address: &t.admin,
        invoke: &MockAuthInvoke {
            contract: &t.vault.address,
            fn_name: "extend_grace",
            args: (0u32, 10u32).into_val(&t.e),
            sub_invokes: &[],
        },
    }]);
    assert!(t.vault.try_extend_grace(&0, &10).is_err());
    t.e.mock_all_auths();
    assert_eq!(t.vault.grace_extension(&0), 0);
}

#[test]
fn extend_grace_needs_a_live_loan_and_sane_values() {
    let t = setup();
    assert_eq!(t.vault.try_extend_grace(&0, &10), Err(Ok(VaultError::WrongState)));
    disbursed(&t);
    assert_eq!(t.vault.try_extend_grace(&2, &10), Err(Ok(VaultError::BadPeriod)));
    assert_eq!(t.vault.try_extend_grace(&0, &0), Err(Ok(VaultError::InvalidAmount)));
    assert_eq!(t.vault.try_extend_grace(&0, &518_401), Err(Ok(VaultError::ExtensionTooLong)));
    t.vault.extend_grace(&0, &518_400);
    assert_eq!(t.vault.try_extend_grace(&0, &1), Err(Ok(VaultError::ExtensionTooLong)));
    t.e.ledger().set_sequence_number(DUE1 + GRACE + 1);
    t.vault.declare_default(&1);
    assert_eq!(t.vault.try_extend_grace(&0, &1), Err(Ok(VaultError::WrongState)));
}

#[test]
fn upgrade_needs_the_admin() {
    let t = setup();
    t.e.set_auths(&[]);
    let hash = soroban_sdk::BytesN::from_array(&t.e, &[0u8; 32]);
    assert!(t.vault.try_upgrade(&hash).is_err());
}

// ═══════════════════════════════════════════════════════
//  Who may not. One test per function that calls require_auth: every other
//  party signs the same call and is refused, then the right party signs the
//  same call and it goes through (so the refusal was about who signed).
//  The constructor test is the exception: it only checks that the admin's
//  signature is required.
// ═══════════════════════════════════════════════════════

/// Only `who` signs, and only the vault call `func(args)`.
fn sign(e: &Env, vault: &Address, who: &Address, func: &str, args: Vec<soroban_sdk::Val>) {
    e.mock_auths(&[MockAuth {
        address: who,
        invoke: &MockAuthInvoke { contract: vault, fn_name: func, args, sub_invokes: &[] },
    }]);
}

/// Admin, trustee, borrower and an outsider, minus the one who may sign.
fn everyone_but(t: &T, allowed: &Address) -> std::vec::Vec<Address> {
    [t.admin.clone(), t.trustee.clone(), t.borrower.clone(), Address::generate(&t.e)]
        .into_iter()
        .filter(|a| a != allowed)
        .collect()
}

#[test]
fn only_the_admin_signs_the_constructor() {
    let t = setup();
    let admin = Address::generate(&t.e);
    let other = Address::generate(&t.e);
    t.e.register(RepaymentVault, (&admin, &other, &other, &other));
    assert!(t.e.auths().iter().any(|(who, _)| *who == admin));
}

#[test]
fn only_the_admin_configures() {
    let e = Env::default();
    e.mock_all_auths();
    e.ledger().set_sequence_number(100);
    let (v, usdc) = fresh_vault(&e, (1, 0, 0, 0));
    let admin = v.links().0;
    let (tr, bo) = (Address::generate(&e), Address::generate(&e));
    let dues = vec![&e, 200u32];
    let args: Vec<soroban_sdk::Val> =
        (tr.clone(), bo.clone(), usdc.clone(), 1i128, dues.clone(), 1u32, 1i128).into_val(&e);
    for who in [tr.clone(), bo.clone(), Address::generate(&e)] {
        sign(&e, &v.address, &who, "configure", args.clone());
        assert!(v.try_configure(&tr, &bo, &usdc, &1, &dues, &1, &1).is_err());
    }
    sign(&e, &v.address, &admin, "configure", args);
    v.configure(&tr, &bo, &usdc, &1, &dues, &1, &1);
}

#[test]
fn only_the_trustee_disburses() {
    let t = setup();
    fund(&t);
    let args: Vec<soroban_sdk::Val> = (500i128,).into_val(&t.e);
    for who in everyone_but(&t, &t.trustee) {
        sign(&t.e, &t.vault.address, &who, "disburse", args.clone());
        assert!(t.vault.try_disburse(&500).is_err());
    }
    assert_eq!(t.usdc.balance(&t.borrower), 0);
    sign(&t.e, &t.vault.address, &t.trustee, "disburse", args);
    t.vault.disburse(&500);
    assert_eq!(t.usdc.balance(&t.borrower), 500);
}

#[test]
fn only_the_borrower_pays_in_and_must_sign_the_vault_call() {
    let t = setup();
    disbursed(&t);
    let args: Vec<soroban_sdk::Val> = (0u32, COUPON).into_val(&t.e);
    let transfer: Vec<soroban_sdk::Val> =
        (t.borrower.clone(), t.vault.address.clone(), COUPON).into_val(&t.e);
    for who in everyone_but(&t, &t.borrower) {
        sign(&t.e, &t.vault.address, &who, "pay_in", args.clone());
        assert!(t.vault.try_pay_in(&0, &COUPON).is_err());
    }
    // A signature over the token transfer alone must not be enough: it does not
    // say which period the money is for.
    sign(&t.e, &t.usdc.address, &t.borrower, "transfer", transfer.clone());
    assert!(t.vault.try_pay_in(&0, &COUPON).is_err());
    assert_eq!(t.vault.period_status(&0), (DUE0, 0, false));
    t.e.mock_auths(&[MockAuth {
        address: &t.borrower,
        invoke: &MockAuthInvoke {
            contract: &t.vault.address,
            fn_name: "pay_in",
            args,
            sub_invokes: &[MockAuthInvoke {
                contract: &t.usdc.address,
                fn_name: "transfer",
                args: transfer,
                sub_invokes: &[],
            }],
        },
    }]);
    t.vault.pay_in(&0, &COUPON);
    assert_eq!(t.vault.period_status(&0), (DUE0, COUPON, false));
}

#[test]
fn only_the_admin_pays_a_coupon() {
    let t = setup();
    disbursed(&t);
    t.e.ledger().set_sequence_number(DUE0);
    let (r, a) = split(&t);
    let args: Vec<soroban_sdk::Val> =
        (0u32, r.clone(), a.clone(), t.treasury.clone(), 0i128).into_val(&t.e);
    for who in everyone_but(&t, &t.admin) {
        sign(&t.e, &t.vault.address, &who, "pay_coupon", args.clone());
        assert!(t.vault.try_pay_coupon(&0, &r, &a, &t.treasury, &0).is_err());
    }
    assert_eq!(t.usdc.balance(&t.inv1), 0);
    sign(&t.e, &t.vault.address, &t.admin, "pay_coupon", args);
    t.vault.pay_coupon(&0, &r, &a, &t.treasury, &0);
    assert_eq!(t.usdc.balance(&t.inv1), 60);
}

#[test]
fn only_the_admin_matures() {
    let t = setup();
    both_coupons_paid(&t);
    let args: Vec<soroban_sdk::Val> = (PRINCIPAL,).into_val(&t.e);
    for who in everyone_but(&t, &t.admin) {
        sign(&t.e, &t.vault.address, &who, "mature", args.clone());
        assert!(t.vault.try_mature(&PRINCIPAL).is_err());
    }
    assert_eq!(t.settlement.get_balance(), 0);
    sign(&t.e, &t.vault.address, &t.admin, "mature", args);
    t.vault.mature(&PRINCIPAL);
    assert_eq!(t.settlement.get_balance(), PRINCIPAL);
}

#[test]
fn only_the_trustee_declares_default() {
    let t = setup();
    disbursed(&t);
    t.e.ledger().set_sequence_number(DUE0 + GRACE + 1);
    let args: Vec<soroban_sdk::Val> = (0u32,).into_val(&t.e);
    for who in everyone_but(&t, &t.trustee) {
        sign(&t.e, &t.vault.address, &who, "declare_default", args.clone());
        assert!(t.vault.try_declare_default(&0).is_err());
    }
    assert_eq!(t.vault.state(), STATE_DISBURSED);
    sign(&t.e, &t.vault.address, &t.trustee, "declare_default", args);
    t.vault.declare_default(&0);
    assert_eq!(t.vault.state(), STATE_DEFAULTED);
}

#[test]
fn only_the_trustee_extends_grace() {
    let t = setup();
    disbursed(&t);
    let args: Vec<soroban_sdk::Val> = (0u32, 10u32).into_val(&t.e);
    for who in everyone_but(&t, &t.trustee) {
        sign(&t.e, &t.vault.address, &who, "extend_grace", args.clone());
        assert!(t.vault.try_extend_grace(&0, &10).is_err());
    }
    assert_eq!(t.vault.grace_extension(&0), 0);
    sign(&t.e, &t.vault.address, &t.trustee, "extend_grace", args);
    assert_eq!(t.vault.extend_grace(&0, &10), 10);
}

#[test]
fn only_the_trustee_recovers() {
    let t = setup();
    disbursed(&t);
    t.e.ledger().set_sequence_number(DUE0 + GRACE + 1);
    t.vault.declare_default(&0);
    let args: Vec<soroban_sdk::Val> = ().into_val(&t.e);
    for who in everyone_but(&t, &t.trustee) {
        sign(&t.e, &t.vault.address, &who, "recover", args.clone());
        assert!(t.vault.try_recover().is_err());
    }
    assert_eq!(t.settlement.get_balance(), 0);
    sign(&t.e, &t.vault.address, &t.trustee, "recover", args);
    assert_eq!(t.vault.recover(), 100);
}

#[test]
fn only_the_admin_upgrades() {
    let t = setup();
    // A real WASM, so the call would succeed if the signature were not checked.
    let wasm: &[u8] = include_bytes!("../../../deploy/wasm/repayment_vault_v1.wasm");
    let hash = t.e.deployer().upload_contract_wasm(wasm);
    let args: Vec<soroban_sdk::Val> = (hash.clone(),).into_val(&t.e);
    for who in everyone_but(&t, &t.admin) {
        sign(&t.e, &t.vault.address, &who, "upgrade", args.clone());
        assert!(t.vault.try_upgrade(&hash).is_err());
    }
    assert_eq!(t.vault.version(), 3);
    sign(&t.e, &t.vault.address, &t.admin, "upgrade", args);
    t.vault.upgrade(&hash);
    assert_eq!(t.vault.version(), 1);
}

// ═══════════════════════════════════════════════════════
//  v3: pay_coupon_pro_rata (split computed on-chain from token holdings)
// ═══════════════════════════════════════════════════════

/// Registers the offering's security token, points the mock sale at it and
/// gives each holder its balance.
fn holdings(t: &T, balances: &[(&Address, i128)]) -> token::Client<'static> {
    let sac = t.e.register_stellar_asset_contract_v2(Address::generate(&t.e));
    let admin = token::StellarAssetClient::new(&t.e, &sac.address());
    for (who, b) in balances {
        admin.mint(who, b);
    }
    t.sale.set_token(&sac.address());
    token::Client::new(&t.e, &sac.address())
}

#[test]
fn pro_rata_pays_by_holdings() {
    let t = setup();
    disbursed(&t);
    holdings(&t, &[(&t.inv1, 600), (&t.inv2, 400)]);
    t.e.ledger().set_sequence_number(DUE0);
    t.vault.pay_coupon_pro_rata(&0, &vec![&t.e, t.inv1.clone(), t.inv2.clone()], &t.treasury, &0);
    assert_eq!(t.usdc.balance(&t.inv1), 60);
    assert_eq!(t.usdc.balance(&t.inv2), 40);
    assert_eq!(t.vault.state(), STATE_REPAYING);
    assert_eq!(t.vault.period_status(&0).2, true);
    // Idempotent per period, like pay_coupon.
    t.vault.pay_coupon_pro_rata(&0, &vec![&t.e, t.inv1.clone(), t.inv2.clone()], &t.treasury, &0);
    assert_eq!(t.usdc.balance(&t.inv1), 60);
}

#[test]
fn pro_rata_refuses_a_duplicate_holder() {
    let t = setup();
    disbursed(&t);
    holdings(&t, &[(&t.inv1, 600), (&t.inv2, 400)]);
    t.e.ledger().set_sequence_number(DUE0);
    let r = t.vault.try_pay_coupon_pro_rata(
        &0,
        &vec![&t.e, t.inv1.clone(), t.inv1.clone(), t.inv2.clone()],
        &t.treasury,
        &0,
    );
    assert_eq!(r, Err(Ok(VaultError::DuplicateHolder)));
    assert_eq!(t.usdc.balance(&t.inv1), 0);
}

#[test]
fn pro_rata_refuses_a_list_missing_a_holder() {
    let t = setup();
    disbursed(&t);
    holdings(&t, &[(&t.inv1, 600), (&t.inv2, 400)]);
    t.e.ledger().set_sequence_number(DUE0);
    let r = t.vault.try_pay_coupon_pro_rata(&0, &vec![&t.e, t.inv1.clone()], &t.treasury, &0);
    assert_eq!(r, Err(Ok(VaultError::HoldersMismatch)));
    assert_eq!(t.vault.period_status(&0).2, false);
}

#[test]
fn pro_rata_skips_a_listed_address_with_no_tokens() {
    let t = setup();
    disbursed(&t);
    holdings(&t, &[(&t.inv1, 600), (&t.inv2, 400)]);
    let stranger = Address::generate(&t.e);
    t.e.ledger().set_sequence_number(DUE0);
    t.vault.pay_coupon_pro_rata(
        &0,
        &vec![&t.e, t.inv1.clone(), stranger.clone(), t.inv2.clone()],
        &t.treasury,
        &0,
    );
    assert_eq!(t.usdc.balance(&t.inv1), 60);
    assert_eq!(t.usdc.balance(&t.inv2), 40);
    assert_eq!(t.usdc.balance(&stranger), 0);
}

#[test]
fn pro_rata_rounds_down_and_keeps_the_remainder_in_the_vault() {
    let t = setup();
    disbursed(&t);
    let inv3 = Address::generate(&t.e);
    holdings(&t, &[(&t.inv1, 333), (&t.inv2, 333), (&inv3, 334)]);
    t.e.ledger().set_sequence_number(DUE0);
    let before = t.usdc.balance(&t.vault.address);
    t.vault.pay_coupon_pro_rata(
        &0,
        &vec![&t.e, t.inv1.clone(), t.inv2.clone(), inv3.clone()],
        &t.treasury,
        &0,
    );
    // 100 * 333 / 1000 = 33.3 -> 33; 100 * 334 / 1000 = 33.4 -> 33.
    assert_eq!(t.usdc.balance(&t.inv1), 33);
    assert_eq!(t.usdc.balance(&t.inv2), 33);
    assert_eq!(t.usdc.balance(&inv3), 33);
    assert_eq!(t.usdc.balance(&t.vault.address), before - 99);
}

#[test]
fn pro_rata_follows_pay_coupon_rules() {
    let t = setup();
    disbursed(&t);
    holdings(&t, &[(&t.inv1, 600), (&t.inv2, 400)]);
    let both = vec![&t.e, t.inv1.clone(), t.inv2.clone()];
    // Not due yet.
    assert_eq!(t.vault.try_pay_coupon_pro_rata(&0, &both, &t.treasury, &0), Err(Ok(VaultError::NotDue)));
    // Out of order.
    t.e.ledger().set_sequence_number(DUE1);
    assert_eq!(
        t.vault.try_pay_coupon_pro_rata(&1, &both, &t.treasury, &0),
        Err(Ok(VaultError::PreviousPeriodOpen))
    );
    // Empty list.
    assert_eq!(
        t.vault.try_pay_coupon_pro_rata(&0, &Vec::new(&t.e), &t.treasury, &0),
        Err(Ok(VaultError::LengthMismatch))
    );
}

#[test]
fn only_the_admin_pays_a_pro_rata_coupon() {
    let t = setup();
    disbursed(&t);
    holdings(&t, &[(&t.inv1, 600), (&t.inv2, 400)]);
    t.e.ledger().set_sequence_number(DUE0);
    let both = vec![&t.e, t.inv1.clone(), t.inv2.clone()];
    let args: Vec<soroban_sdk::Val> = (0u32, both.clone(), t.treasury.clone(), 0i128).into_val(&t.e);
    for who in everyone_but(&t, &t.admin) {
        sign(&t.e, &t.vault.address, &who, "pay_coupon_pro_rata", args.clone());
        assert!(t.vault.try_pay_coupon_pro_rata(&0, &both, &t.treasury, &0).is_err());
    }
    assert_eq!(t.usdc.balance(&t.inv1), 0);
    // The admin signs only the vault call; the distributor's transfers out of
    // the vault go through on the vault's own pre-authorization.
    sign(&t.e, &t.vault.address, &t.admin, "pay_coupon_pro_rata", args);
    t.vault.pay_coupon_pro_rata(&0, &both, &t.treasury, &0);
    assert_eq!(t.usdc.balance(&t.inv1), 60);
    assert_eq!(t.usdc.balance(&t.inv2), 40);
}

#[test]
fn pro_rata_pays_the_fee_on_top() {
    let t = setup();
    disbursed(&t);
    holdings(&t, &[(&t.inv1, 600), (&t.inv2, 400)]);
    t.usdc_admin.mint(&t.vault.address, &10); // the fee comes out of the vault balance
    t.e.ledger().set_sequence_number(DUE0);
    t.vault.pay_coupon_pro_rata(&0, &vec![&t.e, t.inv1.clone(), t.inv2.clone()], &t.treasury, &10);
    assert_eq!(t.usdc.balance(&t.inv1), 60);
    assert_eq!(t.usdc.balance(&t.inv2), 40);
    assert_eq!(t.usdc.balance(&t.treasury), 10);
    assert_eq!(t.usdc.balance(&t.vault.address), 0);
}

#[test]
fn pro_rata_skips_a_holder_whose_share_rounds_to_zero() {
    let t = setup();
    disbursed(&t);
    let dust = Address::generate(&t.e);
    holdings(&t, &[(&t.inv1, 999), (&dust, 1)]);
    t.e.ledger().set_sequence_number(DUE0);
    // 100 * 999 / 1000 = 99.9 -> 99; 100 * 1 / 1000 = 0.1 -> 0, left out of the batch.
    t.vault.pay_coupon_pro_rata(&0, &vec![&t.e, t.inv1.clone(), dust.clone()], &t.treasury, &0);
    assert_eq!(t.usdc.balance(&t.inv1), 99);
    assert_eq!(t.usdc.balance(&dust), 0);
    assert_eq!(t.usdc.balance(&t.vault.address), 1);
}

#[test]
fn pro_rata_is_refused_after_default() {
    let t = setup();
    disbursed(&t);
    holdings(&t, &[(&t.inv1, 600), (&t.inv2, 400)]);
    t.e.ledger().set_sequence_number(DUE0 + GRACE + 1);
    t.vault.declare_default(&0);
    assert_eq!(
        t.vault.try_pay_coupon_pro_rata(&0, &vec![&t.e, t.inv1.clone(), t.inv2.clone()], &t.treasury, &0),
        Err(Ok(VaultError::Defaulted))
    );
}
