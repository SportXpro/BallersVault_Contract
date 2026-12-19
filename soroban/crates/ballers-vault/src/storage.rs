use soroban_sdk::{contracttype, Address, Env, IntoVal, TryFromVal, Val, Vec};

use crate::errors::Error;
use crate::types::{Config, Dispute, Fund, Milestone, Passport, Player, PurchaseRequest, RoleInfo};

/// Ledgers per day at the ~5s close time.
const DAY: u32 = 17_280;
pub const BUMP_THRESHOLD: u32 = 30 * DAY;
pub const BUMP_TO: u32 = 120 * DAY;

/// Purchase requests per fund. Bounds the release log a passport sync walks.
pub const MAX_REQUESTS_PER_FUND: u32 = 64;
pub const MAX_VERIFIER_THRESHOLD: u32 = 10;
pub const MAX_DISPUTE_WINDOW_SECS: u64 = 30 * 24 * 60 * 60;

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    // Instance storage
    Admin,
    PendingAdmin,
    Token,
    Config,
    Paused,
    NextPlayerId,
    NextFundId,
    NextRequestId,
    NextDisputeId,
    NextMilestoneId,
    // Persistent storage
    Role(Address),
    Player(u64),
    Fund(u64),
    /// Total contributed by a sponsor to a fund.
    Contribution(u64, Address),
    /// Marks that a sponsor has supported a player (for the passport's distinct-player count).
    SponsorPlayer(Address, u64),
    /// Ordered ids of released requests in a fund.
    FundReleases(u64),
    /// How many entries of `FundReleases` a sponsor's passport already counts.
    PassportCursor(Address, u64),
    Refunded(u64, Address),
    Request(u64),
    Approval(u64, Address),
    Dispute(u64),
    Milestone(u64),
    Passport(Address),
}

// ---- instance -------------------------------------------------------------------------------

pub fn bump_instance(env: &Env) {
    env.storage().instance().extend_ttl(BUMP_THRESHOLD, BUMP_TO);
}

pub fn has_admin(env: &Env) -> bool {
    env.storage().instance().has(&DataKey::Admin)
}

pub fn admin(env: &Env) -> Result<Address, Error> {
    env.storage()
        .instance()
        .get(&DataKey::Admin)
        .ok_or(Error::NotInitialized)
}

pub fn set_admin(env: &Env, admin: &Address) {
    env.storage().instance().set(&DataKey::Admin, admin);
}

pub fn pending_admin(env: &Env) -> Option<Address> {
    env.storage().instance().get(&DataKey::PendingAdmin)
}

pub fn set_pending_admin(env: &Env, who: Option<&Address>) {
    match who {
        Some(a) => env.storage().instance().set(&DataKey::PendingAdmin, a),
        None => env.storage().instance().remove(&DataKey::PendingAdmin),
    }
}

pub fn token(env: &Env) -> Result<Address, Error> {
    env.storage()
        .instance()
        .get(&DataKey::Token)
        .ok_or(Error::NotInitialized)
}

pub fn set_token(env: &Env, token: &Address) {
    env.storage().instance().set(&DataKey::Token, token);
}

pub fn config(env: &Env) -> Result<Config, Error> {
    env.storage()
        .instance()
        .get(&DataKey::Config)
        .ok_or(Error::NotInitialized)
}

pub fn set_config(env: &Env, config: &Config) {
    env.storage().instance().set(&DataKey::Config, config);
}

pub fn is_paused(env: &Env) -> bool {
    env.storage()
        .instance()
        .get(&DataKey::Paused)
        .unwrap_or(false)
}

pub fn set_paused(env: &Env, paused: bool) {
    env.storage().instance().set(&DataKey::Paused, &paused);
}

/// Returns the next id for a counter key and advances it. Ids start at 1.
pub fn next_id(env: &Env, key: DataKey) -> Result<u64, Error> {
    let current: u64 = env.storage().instance().get(&key).unwrap_or(0);
    let next = current.checked_add(1).ok_or(Error::Overflow)?;
    env.storage().instance().set(&key, &next);
    Ok(next)
}

// ---- persistent -----------------------------------------------------------------------------

fn get<V: TryFromVal<Env, Val>>(env: &Env, key: &DataKey) -> Option<V> {
    let store = env.storage().persistent();
    let value = store.get(key);
    if value.is_some() {
        store.extend_ttl(key, BUMP_THRESHOLD, BUMP_TO);
    }
    value
}

fn put<V: IntoVal<Env, Val>>(env: &Env, key: &DataKey, value: &V) {
    let store = env.storage().persistent();
    store.set(key, value);
    store.extend_ttl(key, BUMP_THRESHOLD, BUMP_TO);
}

pub fn role(env: &Env, who: &Address) -> Option<RoleInfo> {
    get(env, &DataKey::Role(who.clone()))
}

pub fn set_role(env: &Env, who: &Address, info: &RoleInfo) {
    put(env, &DataKey::Role(who.clone()), info);
}

pub fn player(env: &Env, id: u64) -> Result<Player, Error> {
    get(env, &DataKey::Player(id)).ok_or(Error::PlayerNotFound)
}

pub fn set_player(env: &Env, p: &Player) {
    put(env, &DataKey::Player(p.id), p);
}

pub fn fund(env: &Env, id: u64) -> Result<Fund, Error> {
    get(env, &DataKey::Fund(id)).ok_or(Error::FundNotFound)
}

pub fn set_fund(env: &Env, f: &Fund) {
    put(env, &DataKey::Fund(f.id), f);
}

pub fn contribution(env: &Env, fund_id: u64, sponsor: &Address) -> i128 {
    get(env, &DataKey::Contribution(fund_id, sponsor.clone())).unwrap_or(0)
}

pub fn set_contribution(env: &Env, fund_id: u64, sponsor: &Address, amount: i128) {
    put(
        env,
        &DataKey::Contribution(fund_id, sponsor.clone()),
        &amount,
    );
}

pub fn has_supported_player(env: &Env, sponsor: &Address, player_id: u64) -> bool {
    get::<bool>(env, &DataKey::SponsorPlayer(sponsor.clone(), player_id)).unwrap_or(false)
}

pub fn mark_supported_player(env: &Env, sponsor: &Address, player_id: u64) {
    put(
        env,
        &DataKey::SponsorPlayer(sponsor.clone(), player_id),
        &true,
    );
}

pub fn fund_releases(env: &Env, fund_id: u64) -> Vec<u64> {
    get(env, &DataKey::FundReleases(fund_id)).unwrap_or_else(|| Vec::new(env))
}

pub fn set_fund_releases(env: &Env, fund_id: u64, ids: &Vec<u64>) {
    put(env, &DataKey::FundReleases(fund_id), ids);
}

pub fn passport_cursor(env: &Env, sponsor: &Address, fund_id: u64) -> u32 {
    get(env, &DataKey::PassportCursor(sponsor.clone(), fund_id)).unwrap_or(0)
}

pub fn set_passport_cursor(env: &Env, sponsor: &Address, fund_id: u64, cursor: u32) {
    put(
        env,
        &DataKey::PassportCursor(sponsor.clone(), fund_id),
        &cursor,
    );
}

pub fn is_refunded(env: &Env, fund_id: u64, sponsor: &Address) -> bool {
    get::<bool>(env, &DataKey::Refunded(fund_id, sponsor.clone())).unwrap_or(false)
}

pub fn mark_refunded(env: &Env, fund_id: u64, sponsor: &Address) {
    put(env, &DataKey::Refunded(fund_id, sponsor.clone()), &true);
}

pub fn request(env: &Env, id: u64) -> Result<PurchaseRequest, Error> {
    get(env, &DataKey::Request(id)).ok_or(Error::RequestNotFound)
}

pub fn set_request(env: &Env, r: &PurchaseRequest) {
    put(env, &DataKey::Request(r.id), r);
}

pub fn has_approved(env: &Env, request_id: u64, verifier: &Address) -> bool {
    get::<bool>(env, &DataKey::Approval(request_id, verifier.clone())).unwrap_or(false)
}

pub fn mark_approved(env: &Env, request_id: u64, verifier: &Address) {
    put(env, &DataKey::Approval(request_id, verifier.clone()), &true);
}

pub fn dispute(env: &Env, id: u64) -> Result<Dispute, Error> {
    get(env, &DataKey::Dispute(id)).ok_or(Error::DisputeNotFound)
}

pub fn set_dispute(env: &Env, d: &Dispute) {
    put(env, &DataKey::Dispute(d.id), d);
}

pub fn milestone(env: &Env, id: u64) -> Result<Milestone, Error> {
    get(env, &DataKey::Milestone(id)).ok_or(Error::MilestoneNotFound)
}

pub fn set_milestone(env: &Env, m: &Milestone) {
    put(env, &DataKey::Milestone(m.id), m);
}

pub fn passport(env: &Env, sponsor: &Address) -> Passport {
    get(env, &DataKey::Passport(sponsor.clone())).unwrap_or_else(Passport::empty)
}

pub fn set_passport(env: &Env, sponsor: &Address, p: &Passport) {
    put(env, &DataKey::Passport(sponsor.clone()), p);
}
