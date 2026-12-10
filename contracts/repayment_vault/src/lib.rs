#![no_std]
//! repayment_vault — one vault per offering, with a trustee who arbitrates
//! release and default, as in a debenture.
//!
//! The offering's `token_sale` is created with `company = <this vault>`, so the
//! raise lands here when the sale closes. From then on the money moves only by
//! rule of this contract:
//!
//! ```text
//! Raising ──sync_raise──► Funded ──disburse──► Disbursed ──pay_in──► Repaying
//!    │                     (trustee)                                    │
//!    └─sync_raise─► Refunding (refunds are token_sale's own)            │
//!                                                                       ├─mature──► Matured ──mark_settled──► Settled
//!                                                                       └─declare_default──► Defaulted ──recover──► Recovered
//!                                                                          (trustee)                      (trustee)
//! ```
//!
//! Coupons go out through `yield_distributor.distribute(payer = vault, ...)`;
//! principal goes through `maturity_settlement.deposit(depositor = vault, ...)`
//! and is paid by its `settle_batch`. Both callees move USDC with
//! `usdc.transfer(vault, ...)` one level below the vault's own call, so the
//! vault pre-authorizes exactly those transfers with
//! `authorize_as_current_contract`.
//!
//! Every state-changing function follows checks-effects-interactions: the
//! state write lands before any external call.

use soroban_sdk::{
    auth::{ContractContext, InvokerContractAuthEntry, SubContractInvocation},
    contract, contractclient, contracterror, contractevent, contractimpl, contracttype, token,
    Address, BytesN, Env, IntoVal, Symbol, Vec,
};

const CONTRACT_VERSION: u32 = 3;

// Vault states, stored as u32 so an upgrade can add states without
// re-encoding storage.
pub const STATE_RAISING: u32 = 0;
pub const STATE_FUNDED: u32 = 1;
pub const STATE_DISBURSED: u32 = 2;
pub const STATE_REPAYING: u32 = 3;
pub const STATE_MATURED: u32 = 4;
pub const STATE_SETTLED: u32 = 5;
pub const STATE_DEFAULTED: u32 = 6;
pub const STATE_RECOVERED: u32 = 7;
pub const STATE_REFUNDING: u32 = 8;

// token_sale v8 raise snapshot values (get_raise -> (mode, state, target, raised)).
const SALE_MODE_ESCROW: u32 = 1;
const SALE_STATE_RAISING: u32 = 0;
const SALE_STATE_CLOSED: u32 = 1;
const SALE_STATE_FAILED: u32 = 2;

/// Upper bound on the coupon schedule, so one config read stays cheap.
const MAX_PERIODS: u32 = 64;

/// v2: most grace the trustee may add to one period, in total (~30 days).
const MAX_GRACE_EXTENSION: u32 = 518_400;

const TTL_THRESHOLD: u32 = 17_280; // ~1 day at 5 s ledgers
const TTL_EXTEND: u32 = 518_400; // ~30 days

// Canonical USDC Stellar Asset Contract, the same constants as the other three
// contracts. `testing` builds skip the check so unit tests can use generated SACs.
#[cfg(feature = "testnet")]
const USDC_SAC: &str = "CBIELTK6YBZJU5UP2WWQEUCYKLPU6AUNZ2BQ4WWFEIE3USCIHMXQDAMA";
#[cfg(feature = "mainnet")]
const USDC_SAC: &str = "CCW67TSZV3SSS2HXMBQ5JFGCKJNXKZM7UQUWUZPUTHXSTZLEO7SJMI75";

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum VaultError {
    NotConfigured = 1,
    AlreadyConfigured = 2,
    WrongState = 3,
    InvalidAmount = 4,
    InvalidSchedule = 5,
    UnauthorizedToken = 6,
    SaleNotFresh = 7,
    InsufficientBalance = 8,
    BadPeriod = 9,
    NotDue = 10,
    PreviousPeriodOpen = 11,
    LengthMismatch = 12,
    CouponMismatch = 13,
    NotInDefault = 14,
    BelowPrincipal = 15,
    NotSettled = 16,
    Defaulted = 17,
    TrusteeIsBorrower = 18,
    // v2
    ExtensionTooLong = 19,
    // v3
    DuplicateHolder = 20,
    HoldersMismatch = 21,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Config {
    pub trustee: Address,
    pub borrower: Address,
    pub usdc: Address,
    /// Total coupon paid to all holders in each period, in USDC stroops.
    pub coupon_amount: i128,
    /// Absolute ledger at which each period falls due. Strictly increasing.
    /// The last entry is maturity.
    pub due_ledgers: Vec<u32>,
    /// Ledgers after a due date before the trustee may declare default.
    pub grace_ledgers: u32,
    /// Principal returned at maturity, in USDC stroops.
    pub principal: i128,
}

// APPEND-ONLY: an upgrade may add variants at the end, never reorder.
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    Sale,
    Distributor,
    Settlement,
    Config,
    State,
    PaidIn(u32),
    Distributed(u32),
    DefaultedPeriod,
    SentToSettlement,
    // v2: extra grace ledgers the trustee granted to a period.
    GraceExtra(u32),
}

// ── Events ──────────────────────────────────────────────────────────────

#[contractevent]
pub struct Configured {
    pub coupon_amount: i128,
    pub principal: i128,
    pub periods: u32,
}

#[contractevent]
pub struct StateChanged {
    pub state: u32,
}

#[contractevent]
pub struct Disbursed {
    pub amount: i128,
}

#[contractevent]
pub struct PaidIn {
    #[topic]
    pub period: u32,
    pub amount: i128,
}

#[contractevent]
pub struct CouponPaid {
    #[topic]
    pub period: u32,
    pub amount: i128,
    pub fee: i128,
}

#[contractevent]
pub struct Matured {
    pub amount: i128,
}

#[contractevent]
pub struct DefaultDeclared {
    #[topic]
    pub period: u32,
    pub ledger: u32,
}

#[contractevent]
pub struct GraceExtended {
    #[topic]
    pub period: u32,
    pub ledgers: u32,
    pub total: u32,
}

#[contractevent]
pub struct Recovered {
    pub amount: i128,
}

/// Mirror of token_sale's `Offer`, decoded by field name. v3 reads only
/// `sell_token` (the offering's security token).
#[contracttype]
#[derive(Clone)]
pub struct Offer {
    pub admin: Address,
    pub seller: Address,
    pub sell_token: Address,
    pub buy_token: Address,
    pub treasury: Address,
    pub company: Address,
    pub fixed_fee: i128,
    pub sell_price: u32,
    pub buy_price: u32,
    pub is_active: bool,
    pub deadline_ledger: u32,
    pub min_buy_amount: i128,
    pub max_buy_per_buyer: i128,
}

#[contractclient(name = "SaleClient")]
pub trait SaleInterface {
    fn get_raise(e: Env) -> (u32, u32, i128, i128);
    fn get_offer(e: Env) -> Offer;
}

#[contractclient(name = "DistributorClient")]
pub trait DistributorInterface {
    fn distribute(
        env: Env,
        payer: Address,
        token: Address,
        recipients: Vec<Address>,
        amounts: Vec<i128>,
        fee_recipient: Address,
        fee_amount: i128,
    );
}

#[contractclient(name = "SettlementClient")]
pub trait SettlementInterface {
    fn deposit(env: Env, depositor: Address, amount: i128);
    fn get_balance(env: Env) -> i128;
}

#[contract]
pub struct RepaymentVault;

#[contractimpl]
impl RepaymentVault {
    /// Links the vault to its offering's sale, the coupon distributor and the
    /// offering's settlement contract. Caatinga passes the three IDs with
    /// `${contracts.X.contractId}`.
    pub fn __constructor(
        e: Env,
        admin: Address,
        sale: Address,
        distributor: Address,
        settlement: Address,
    ) {
        admin.require_auth();
        let s = e.storage().instance();
        s.set(&DataKey::Admin, &admin);
        s.set(&DataKey::Sale, &sale);
        s.set(&DataKey::Distributor, &distributor);
        s.set(&DataKey::Settlement, &settlement);
        s.set(&DataKey::State, &STATE_RAISING);
        bump(&e);
    }

    /// Sets the terms. Admin only, once, and only while the sale has raised
    /// nothing yet (call it before `token_sale.set_active`).
    pub fn configure(
        e: Env,
        trustee: Address,
        borrower: Address,
        usdc: Address,
        coupon_amount: i128,
        due_ledgers: Vec<u32>,
        grace_ledgers: u32,
        principal: i128,
    ) -> Result<(), VaultError> {
        admin(&e).require_auth();
        if e.storage().instance().has(&DataKey::Config) {
            return Err(VaultError::AlreadyConfigured);
        }
        validate_canonical_usdc(&e, &usdc)?;
        if trustee == borrower {
            return Err(VaultError::TrusteeIsBorrower);
        }
        if coupon_amount < 0 || principal <= 0 {
            return Err(VaultError::InvalidAmount);
        }
        let n = due_ledgers.len();
        if n == 0 || n > MAX_PERIODS {
            return Err(VaultError::InvalidSchedule);
        }
        let mut prev = e.ledger().sequence();
        for d in due_ledgers.iter() {
            if d <= prev {
                return Err(VaultError::InvalidSchedule);
            }
            prev = d;
        }
        let (mode, sale_state, _target, raised) = sale_client(&e).get_raise();
        if mode != SALE_MODE_ESCROW || sale_state != SALE_STATE_RAISING || raised != 0 {
            return Err(VaultError::SaleNotFresh);
        }
        let cfg = Config {
            trustee,
            borrower,
            usdc,
            coupon_amount,
            due_ledgers,
            grace_ledgers,
            principal,
        };
        e.storage().instance().set(&DataKey::Config, &cfg);
        bump(&e);
        Configured { coupon_amount: cfg.coupon_amount, principal: cfg.principal, periods: n }.publish(&e);
        Ok(())
    }

    /// Permissionless. Reads the sale: closed with the raise in the vault
    /// moves to Funded; failed moves to Refunding (investors refund through
    /// `token_sale.refund`). Still raising returns Raising and changes nothing.
    pub fn sync_raise(e: Env) -> Result<u32, VaultError> {
        let cfg = config_of(&e)?;
        let state = state_of(&e);
        if state != STATE_RAISING {
            return Ok(state);
        }
        let (_mode, sale_state, target, _raised) = sale_client(&e).get_raise();
        let next = if sale_state == SALE_STATE_CLOSED {
            let bal = token::Client::new(&e, &cfg.usdc).balance(&e.current_contract_address());
            if target <= 0 || bal < target {
                return Err(VaultError::InsufficientBalance);
            }
            STATE_FUNDED
        } else if sale_state == SALE_STATE_FAILED {
            STATE_REFUNDING
        } else {
            return Ok(STATE_RAISING);
        };
        set_state(&e, next);
        Ok(next)
    }

    /// Trustee releases `amount` of the raise to the borrower. What is not
    /// released stays in the vault as a reserve for the coupons.
    pub fn disburse(e: Env, amount: i128) -> Result<(), VaultError> {
        let cfg = config_of(&e)?;
        cfg.trustee.require_auth();
        if state_of(&e) != STATE_FUNDED {
            return Err(VaultError::WrongState);
        }
        let usdc = token::Client::new(&e, &cfg.usdc);
        let vault = e.current_contract_address();
        if amount <= 0 || amount > usdc.balance(&vault) {
            return Err(VaultError::InvalidAmount);
        }
        set_state(&e, STATE_DISBURSED);
        usdc.transfer(&vault, &cfg.borrower, &amount);
        Disbursed { amount }.publish(&e);
        Ok(())
    }

    /// Borrower pays in for a period (the coupon; on the last period, the
    /// coupon plus principal). Allowed after default too: it raises what the
    /// trustee recovers for the holders.
    pub fn pay_in(e: Env, period: u32, amount: i128) -> Result<(), VaultError> {
        let cfg = config_of(&e)?;
        cfg.borrower.require_auth();
        check_period(&cfg, period)?;
        if amount <= 0 {
            return Err(VaultError::InvalidAmount);
        }
        let state = state_of(&e);
        if state != STATE_DISBURSED && state != STATE_REPAYING && state != STATE_DEFAULTED {
            return Err(VaultError::WrongState);
        }
        let key = DataKey::PaidIn(period);
        let paid = paid_in_of(&e, period)
            .checked_add(amount)
            .ok_or(VaultError::InvalidAmount)?;
        e.storage().persistent().set(&key, &paid);
        e.storage().persistent().extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND);
        if state == STATE_DISBURSED {
            set_state(&e, STATE_REPAYING);
        } else {
            bump(&e);
        }
        token::Client::new(&e, &cfg.usdc).transfer(&cfg.borrower, &e.current_contract_address(), &amount);
        PaidIn { period, amount }.publish(&e);
        Ok(())
    }

    /// Admin pays one period's coupon to the holders through the
    /// yield_distributor, after the period is due. The split must add up to
    /// `coupon_amount`; `fee` goes to `fee_recipient`.
    /// Idempotent per period: a second call for a paid period is a no-op.
    pub fn pay_coupon(
        e: Env,
        period: u32,
        recipients: Vec<Address>,
        amounts: Vec<i128>,
        fee_recipient: Address,
        fee: i128,
    ) -> Result<(), VaultError> {
        admin(&e).require_auth();
        let cfg = config_of(&e)?;
        pay_coupon_checked(&e, &cfg, period, recipients, amounts, fee_recipient, fee, true)
    }

    /// v3. Admin pays one period's coupon pro rata to token holdings, computed
    /// on-chain: each listed holder gets `coupon_amount * balance / principal`
    /// (rounded down) of the offering's security token, read from the sale.
    /// The list must hold every outstanding token (the balances must add up
    /// to `principal`) and no address twice. Holders whose share rounds to
    /// zero are skipped; the rounding remainder stays in the vault. Same rules
    /// as `pay_coupon` (due date, order, balance, idempotent per period).
    /// `pay_coupon` stays for what a fixed formula cannot express (tax
    /// withholding, a frozen holder, a clawback): the admin still triggers
    /// every payment and chooses which path to use.
    pub fn pay_coupon_pro_rata(
        e: Env,
        period: u32,
        holders: Vec<Address>,
        fee_recipient: Address,
        fee: i128,
    ) -> Result<(), VaultError> {
        admin(&e).require_auth();
        let cfg = config_of(&e)?;
        check_period(&cfg, period)?;
        if is_distributed(&e, period) {
            return Ok(());
        }
        if holders.is_empty() {
            return Err(VaultError::LengthMismatch);
        }
        let security = token::Client::new(&e, &sale_client(&e).get_offer().sell_token);
        let mut balances: Vec<i128> = Vec::new(&e);
        let mut held: i128 = 0;
        for i in 0..holders.len() {
            let h = holders.get(i).unwrap();
            for j in 0..i {
                if holders.get(j).unwrap() == h {
                    return Err(VaultError::DuplicateHolder);
                }
            }
            let b = security.balance(&h);
            held = held.checked_add(b).ok_or(VaultError::InvalidAmount)?;
            balances.push_back(b);
        }
        if held != cfg.principal {
            return Err(VaultError::HoldersMismatch);
        }
        let mut recipients: Vec<Address> = Vec::new(&e);
        let mut amounts: Vec<i128> = Vec::new(&e);
        for i in 0..holders.len() {
            let share = cfg
                .coupon_amount
                .checked_mul(balances.get(i).unwrap())
                .ok_or(VaultError::InvalidAmount)?
                / cfg.principal;
            if share > 0 {
                recipients.push_back(holders.get(i).unwrap());
                amounts.push_back(share);
            }
        }
        pay_coupon_checked(&e, &cfg, period, recipients, amounts, fee_recipient, fee, false)
    }

    /// Admin sends the principal to maturity_settlement after the last due
    /// ledger, once every coupon is paid. Holders are then paid by
    /// `settle_batch`, which also burns their tokens.
    pub fn mature(e: Env, amount: i128) -> Result<(), VaultError> {
        admin(&e).require_auth();
        let cfg = config_of(&e)?;
        if state_of(&e) != STATE_REPAYING {
            return Err(VaultError::WrongState);
        }
        let n = cfg.due_ledgers.len();
        if e.ledger().sequence() < cfg.due_ledgers.get(n - 1).unwrap() {
            return Err(VaultError::NotDue);
        }
        for p in 0..n {
            if !is_distributed(&e, p) {
                return Err(VaultError::PreviousPeriodOpen);
            }
        }
        if amount < cfg.principal {
            return Err(VaultError::BelowPrincipal);
        }
        let vault = e.current_contract_address();
        if amount > token::Client::new(&e, &cfg.usdc).balance(&vault) {
            return Err(VaultError::InsufficientBalance);
        }
        e.storage().instance().set(&DataKey::SentToSettlement, &amount);
        set_state(&e, STATE_MATURED);
        send_to_settlement(&e, &cfg, &vault, amount);
        Matured { amount }.publish(&e);
        Ok(())
    }

    /// Permissionless. Matured moves to Settled once maturity_settlement has
    /// paid everything out (its balance is zero).
    pub fn mark_settled(e: Env) -> Result<(), VaultError> {
        if state_of(&e) != STATE_MATURED {
            return Err(VaultError::WrongState);
        }
        if settlement_client(&e).get_balance() != 0 {
            return Err(VaultError::NotSettled);
        }
        set_state(&e, STATE_SETTLED);
        Ok(())
    }

    /// Trustee declares default on a period that is past its due ledger plus
    /// grace and was not fully paid in (coupon, plus principal on the last
    /// period). Blocks disburse and pay_coupon from then on.
    pub fn declare_default(e: Env, period: u32) -> Result<(), VaultError> {
        let cfg = config_of(&e)?;
        cfg.trustee.require_auth();
        check_period(&cfg, period)?;
        let state = state_of(&e);
        if state != STATE_DISBURSED && state != STATE_REPAYING {
            return Err(VaultError::WrongState);
        }
        let due = cfg.due_ledgers.get(period).unwrap();
        let deadline = (due as u64) + (cfg.grace_ledgers as u64) + (grace_extra_of(&e, period) as u64);
        if (e.ledger().sequence() as u64) <= deadline {
            return Err(VaultError::NotInDefault);
        }
        if paid_in_of(&e, period) >= required_for(&cfg, period) {
            return Err(VaultError::NotInDefault);
        }
        e.storage().instance().set(&DataKey::DefaultedPeriod, &period);
        set_state(&e, STATE_DEFAULTED);
        DefaultDeclared { period, ledger: e.ledger().sequence() }.publish(&e);
        Ok(())
    }

    /// v2. Trustee grants a period more grace before default can be declared
    /// (a waiver agreed with the holders). Cumulative per period, capped at
    /// MAX_GRACE_EXTENSION; only while the loan is out and not in default.
    pub fn extend_grace(e: Env, period: u32, ledgers: u32) -> Result<u32, VaultError> {
        let cfg = config_of(&e)?;
        cfg.trustee.require_auth();
        check_period(&cfg, period)?;
        let state = state_of(&e);
        if state != STATE_DISBURSED && state != STATE_REPAYING {
            return Err(VaultError::WrongState);
        }
        if ledgers == 0 {
            return Err(VaultError::InvalidAmount);
        }
        let total = grace_extra_of(&e, period)
            .checked_add(ledgers)
            .filter(|t| *t <= MAX_GRACE_EXTENSION)
            .ok_or(VaultError::ExtensionTooLong)?;
        e.storage().instance().set(&DataKey::GraceExtra(period), &total);
        bump(&e);
        GraceExtended { period, ledgers, total }.publish(&e);
        Ok(total)
    }

    /// v2. Extra grace granted to a period (0 when none).
    pub fn grace_extension(e: Env, period: u32) -> u32 {
        grace_extra_of(&e, period)
    }

    /// Trustee sends everything left in the vault to maturity_settlement,
    /// where `settle_batch` pays the holders pro rata.
    pub fn recover(e: Env) -> Result<i128, VaultError> {
        let cfg = config_of(&e)?;
        cfg.trustee.require_auth();
        if state_of(&e) != STATE_DEFAULTED {
            return Err(VaultError::WrongState);
        }
        let vault = e.current_contract_address();
        let bal = token::Client::new(&e, &cfg.usdc).balance(&vault);
        if bal <= 0 {
            return Err(VaultError::InsufficientBalance);
        }
        e.storage().instance().set(&DataKey::SentToSettlement, &bal);
        set_state(&e, STATE_RECOVERED);
        send_to_settlement(&e, &cfg, &vault, bal);
        Recovered { amount: bal }.publish(&e);
        Ok(bal)
    }

    // ── Reads (used by `ctg smoke`) ──────────────────────────────────────

    pub fn state(e: Env) -> u32 {
        state_of(&e)
    }

    /// (due ledger, paid in, coupon distributed)
    pub fn period_status(e: Env, period: u32) -> Result<(u32, i128, bool), VaultError> {
        let cfg = config_of(&e)?;
        check_period(&cfg, period)?;
        Ok((cfg.due_ledgers.get(period).unwrap(), paid_in_of(&e, period), is_distributed(&e, period)))
    }

    pub fn config(e: Env) -> Result<Config, VaultError> {
        config_of(&e)
    }

    /// (admin, sale, distributor, settlement) — the wiring Caatinga set.
    pub fn links(e: Env) -> (Address, Address, Address, Address) {
        let s = e.storage().instance();
        (
            s.get(&DataKey::Admin).unwrap(),
            s.get(&DataKey::Sale).unwrap(),
            s.get(&DataKey::Distributor).unwrap(),
            s.get(&DataKey::Settlement).unwrap(),
        )
    }

    pub fn version(_e: Env) -> u32 {
        CONTRACT_VERSION
    }

    // ── Admin ────────────────────────────────────────────────────────────

    pub fn upgrade(e: Env, new_wasm_hash: BytesN<32>) {
        admin(&e).require_auth();
        e.deployer().update_current_contract_wasm(new_wasm_hash);
    }

    /// Permissionless TTL keep-alive.
    pub fn extend_ttl(e: Env) {
        bump(&e);
    }
}

// ── helpers ──────────────────────────────────────────────────────────────

fn bump(e: &Env) {
    e.storage().instance().extend_ttl(TTL_THRESHOLD, TTL_EXTEND);
}

fn admin(e: &Env) -> Address {
    e.storage().instance().get(&DataKey::Admin).unwrap()
}

fn sale_client(e: &Env) -> SaleClient<'_> {
    SaleClient::new(e, &e.storage().instance().get::<_, Address>(&DataKey::Sale).unwrap())
}

fn distributor_client(e: &Env) -> DistributorClient<'_> {
    DistributorClient::new(e, &e.storage().instance().get::<_, Address>(&DataKey::Distributor).unwrap())
}

fn settlement_client(e: &Env) -> SettlementClient<'_> {
    SettlementClient::new(e, &e.storage().instance().get::<_, Address>(&DataKey::Settlement).unwrap())
}

fn config_of(e: &Env) -> Result<Config, VaultError> {
    e.storage().instance().get(&DataKey::Config).ok_or(VaultError::NotConfigured)
}

fn grace_extra_of(e: &Env, period: u32) -> u32 {
    e.storage().instance().get(&DataKey::GraceExtra(period)).unwrap_or(0)
}

fn state_of(e: &Env) -> u32 {
    e.storage().instance().get(&DataKey::State).unwrap_or(STATE_RAISING)
}

fn set_state(e: &Env, s: u32) {
    e.storage().instance().set(&DataKey::State, &s);
    bump(e);
    StateChanged { state: s }.publish(e);
}

fn check_period(cfg: &Config, period: u32) -> Result<(), VaultError> {
    if period >= cfg.due_ledgers.len() {
        return Err(VaultError::BadPeriod);
    }
    Ok(())
}

fn paid_in_of(e: &Env, period: u32) -> i128 {
    e.storage().persistent().get(&DataKey::PaidIn(period)).unwrap_or(0)
}

fn is_distributed(e: &Env, period: u32) -> bool {
    e.storage().persistent().get(&DataKey::Distributed(period)).unwrap_or(false)
}

/// What the borrower owes for a period: the coupon, plus principal on the last.
fn required_for(cfg: &Config, period: u32) -> i128 {
    if period + 1 == cfg.due_ledgers.len() {
        cfg.coupon_amount + cfg.principal
    } else {
        cfg.coupon_amount
    }
}

fn transfer_auth(e: &Env, usdc: &Address, from: &Address, to: &Address, amount: i128) -> InvokerContractAuthEntry {
    InvokerContractAuthEntry::Contract(SubContractInvocation {
        context: ContractContext {
            contract: usdc.clone(),
            fn_name: Symbol::new(e, "transfer"),
            args: (from.clone(), to.clone(), amount).into_val(e),
        },
        sub_invocations: Vec::new(e),
    })
}

/// Shared body of `pay_coupon` and `pay_coupon_pro_rata` (the caller has
/// checked the admin's signature). `exact`: the split must add up to the
/// coupon (manual path); otherwise it may fall short of it by the rounding
/// remainder, never exceed it (pro-rata path).
#[allow(clippy::too_many_arguments)]
fn pay_coupon_checked(
    e: &Env,
    cfg: &Config,
    period: u32,
    recipients: Vec<Address>,
    amounts: Vec<i128>,
    fee_recipient: Address,
    fee: i128,
    exact: bool,
) -> Result<(), VaultError> {
    check_period(cfg, period)?;
    if is_distributed(e, period) {
        return Ok(());
    }
    let state = state_of(e);
    if state == STATE_DEFAULTED || state == STATE_RECOVERED {
        return Err(VaultError::Defaulted);
    }
    if state != STATE_DISBURSED && state != STATE_REPAYING {
        return Err(VaultError::WrongState);
    }
    if e.ledger().sequence() < cfg.due_ledgers.get(period).unwrap() {
        return Err(VaultError::NotDue);
    }
    if period > 0 && !is_distributed(e, period - 1) {
        return Err(VaultError::PreviousPeriodOpen);
    }
    if recipients.is_empty() || recipients.len() != amounts.len() {
        return Err(VaultError::LengthMismatch);
    }
    let mut sum: i128 = 0;
    for a in amounts.iter() {
        if a < 0 {
            return Err(VaultError::InvalidAmount);
        }
        sum = sum.checked_add(a).ok_or(VaultError::InvalidAmount)?;
    }
    if (exact && sum != cfg.coupon_amount) || sum > cfg.coupon_amount {
        return Err(VaultError::CouponMismatch);
    }
    if fee < 0 {
        return Err(VaultError::InvalidAmount);
    }
    let vault = e.current_contract_address();
    let total = sum.checked_add(fee).ok_or(VaultError::InvalidAmount)?;
    if total > token::Client::new(e, &cfg.usdc).balance(&vault) {
        return Err(VaultError::InsufficientBalance);
    }

    // Effects.
    let key = DataKey::Distributed(period);
    e.storage().persistent().set(&key, &true);
    e.storage().persistent().extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND);
    if state == STATE_DISBURSED {
        set_state(e, STATE_REPAYING);
    } else {
        bump(e);
    }

    // Interactions: pre-authorize exactly the transfers the distributor
    // will make from the vault, then call it.
    let mut auths: Vec<InvokerContractAuthEntry> = Vec::new(e);
    for i in 0..recipients.len() {
        let amt = amounts.get(i).unwrap();
        if amt > 0 {
            auths.push_back(transfer_auth(e, &cfg.usdc, &vault, &recipients.get(i).unwrap(), amt));
        }
    }
    if fee > 0 {
        auths.push_back(transfer_auth(e, &cfg.usdc, &vault, &fee_recipient, fee));
    }
    e.authorize_as_current_contract(auths);
    distributor_client(e).distribute(&vault, &cfg.usdc, &recipients, &amounts, &fee_recipient, &fee);
    CouponPaid { period, amount: sum, fee }.publish(e);
    Ok(())
}

fn send_to_settlement(e: &Env, cfg: &Config, vault: &Address, amount: i128) {
    let settlement: Address = e.storage().instance().get(&DataKey::Settlement).unwrap();
    let mut auths: Vec<InvokerContractAuthEntry> = Vec::new(e);
    auths.push_back(transfer_auth(e, &cfg.usdc, vault, &settlement, amount));
    e.authorize_as_current_contract(auths);
    SettlementClient::new(e, &settlement).deposit(vault, &amount);
}

#[allow(unused_variables)]
fn validate_canonical_usdc(e: &Env, usdc: &Address) -> Result<(), VaultError> {
    #[cfg(not(feature = "testing"))]
    {
        let canonical = Address::from_string(&soroban_sdk::String::from_str(e, USDC_SAC));
        if *usdc != canonical {
            return Err(VaultError::UnauthorizedToken);
        }
    }
    Ok(())
}

#[cfg(test)]
mod test;
