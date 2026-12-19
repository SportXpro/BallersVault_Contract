#![no_std]
//! # BallersVault
//!
//! Fund the journey. Verify the progress. Never own the player.
//!
//! A proof-of-impact sponsorship protocol for grassroots football:
//!
//! * **Purpose-locked sponsorship.** Sponsors pay USDC into a fund tied to one player and one
//!   spending category. The money can only leave the contract to a registered supplier approved
//!   for that category, through a purchase request, or back to sponsors if the fund is cancelled.
//!   No player, academy or admin can withdraw it.
//! * **Independent verification.** A payment needs the academy's request, the supplier's invoice
//!   and `verifier_threshold` independent verifier approvals, then survives a dispute window.
//!   One address holds one role, so nobody approves their own request.
//! * **Proof-of-progress.** Academies propose development milestones; independent verifiers
//!   confirm them. Only evidence hashes are stored.
//! * **Sponsor impact passport.** A non-transferable per-sponsor record of verified impact. It is
//!   not a financial instrument and carries no claim on any player's future earnings.
//!
//! No personal information is stored on-chain: players are ids plus commitments (sha256) to
//! private off-chain records held by the BallersVault backend.

mod errors;
mod events;
mod storage;
mod types;

#[cfg(test)]
mod test;

pub use errors::Error;
pub use types::*;

use soroban_sdk::{contract, contractimpl, token, Address, BytesN, ContractExecutable, Env, Vec};

use storage::{DataKey, MAX_DISPUTE_WINDOW_SECS, MAX_REQUESTS_PER_FUND, MAX_VERIFIER_THRESHOLD};

#[contract]
pub struct BallersVault;

// ---- guards ---------------------------------------------------------------------------------

fn require_not_paused(env: &Env) -> Result<(), Error> {
    if storage::is_paused(env) {
        return Err(Error::Paused);
    }
    Ok(())
}

fn require_admin(env: &Env) -> Result<Address, Error> {
    let admin = storage::admin(env)?;
    admin.require_auth();
    Ok(admin)
}

/// Loads an *active* role of the expected kind. Does not check auth.
fn expect_role(env: &Env, who: &Address, role: Role) -> Result<RoleInfo, Error> {
    let info = storage::role(env, who).ok_or(Error::RoleNotFound)?;
    if !info.active {
        return Err(Error::RoleNotFound);
    }
    if info.role != role {
        return Err(Error::WrongRole);
    }
    Ok(info)
}

fn validate_config(verifier_threshold: u32, dispute_window_secs: u64) -> Result<(), Error> {
    if verifier_threshold == 0 || verifier_threshold > MAX_VERIFIER_THRESHOLD {
        return Err(Error::InvalidConfig);
    }
    if dispute_window_secs > MAX_DISPUTE_WINDOW_SECS {
        return Err(Error::InvalidConfig);
    }
    Ok(())
}

fn add(a: i128, b: i128) -> Result<i128, Error> {
    a.checked_add(b).ok_or(Error::Overflow)
}

fn sub(a: i128, b: i128) -> Result<i128, Error> {
    a.checked_sub(b).ok_or(Error::Overflow)
}

fn inc(a: u32, b: u32) -> Result<u32, Error> {
    a.checked_add(b).ok_or(Error::Overflow)
}

/// Returns reserved money from a request to the fund's available balance.
fn uncommit(env: &Env, req: &PurchaseRequest) -> Result<(), Error> {
    let mut fund = storage::fund(env, req.fund_id)?;
    fund.committed = sub(fund.committed, req.amount)?;
    storage::set_fund(env, &fund);
    Ok(())
}

fn emit_request_status(
    env: &Env,
    req: &PurchaseRequest,
    actor: &Address,
    reason_hash: Option<BytesN<32>>,
) {
    events::RequestStatusChanged {
        request_id: req.id,
        status: req.status as u32,
        releasable_at: req.releasable_at,
        actor: actor.clone(),
        reason_hash,
    }
    .publish(env);
}

#[contractimpl]
impl BallersVault {
    // ---- lifecycle & administration ---------------------------------------------------------

    /// Deploy-time initialisation, so no one can front-run an `init` call.
    /// `token` is the Stellar Asset Contract for USDC.
    pub fn __constructor(
        env: Env,
        admin: Address,
        token: Address,
        verifier_threshold: u32,
        dispute_window_secs: u64,
    ) -> Result<(), Error> {
        if storage::has_admin(&env) {
            return Err(Error::AlreadyInitialized);
        }
        validate_config(verifier_threshold, dispute_window_secs)?;
        storage::set_admin(&env, &admin);
        storage::set_token(&env, &token);
        storage::set_config(
            &env,
            &Config {
                verifier_threshold,
                dispute_window_secs,
            },
        );
        storage::bump_instance(&env);
        events::Initialized {
            admin,
            token,
            verifier_threshold,
            dispute_window_secs,
        }
        .publish(&env);
        Ok(())
    }

    pub fn set_config(
        env: Env,
        verifier_threshold: u32,
        dispute_window_secs: u64,
    ) -> Result<(), Error> {
        require_admin(&env)?;
        validate_config(verifier_threshold, dispute_window_secs)?;
        storage::set_config(
            &env,
            &Config {
                verifier_threshold,
                dispute_window_secs,
            },
        );
        storage::bump_instance(&env);
        events::ConfigUpdated {
            verifier_threshold,
            dispute_window_secs,
        }
        .publish(&env);
        Ok(())
    }

    /// Halts contributions, new requests, approvals and releases. Disputes and refunds stay open
    /// so sponsors are never locked out of their safeguards.
    pub fn set_paused(env: Env, paused: bool) -> Result<(), Error> {
        require_admin(&env)?;
        storage::set_paused(&env, paused);
        storage::bump_instance(&env);
        events::PauseChanged { paused }.publish(&env);
        Ok(())
    }

    /// Step one of a two-step admin handover.
    pub fn propose_admin(env: Env, new_admin: Address) -> Result<(), Error> {
        require_admin(&env)?;
        if storage::role(&env, &new_admin).is_some_and(|r| r.active) {
            return Err(Error::AdminCannotHoldRole);
        }
        storage::set_pending_admin(&env, Some(&new_admin));
        storage::bump_instance(&env);
        Ok(())
    }

    pub fn accept_admin(env: Env) -> Result<(), Error> {
        let pending = storage::pending_admin(&env).ok_or(Error::NoPendingAdmin)?;
        pending.require_auth();
        storage::set_admin(&env, &pending);
        storage::set_pending_admin(&env, None);
        storage::bump_instance(&env);
        events::AdminChanged { admin: pending }.publish(&env);
        Ok(())
    }

    pub fn upgrade(env: Env, new_wasm_hash: BytesN<32>) -> Result<(), Error> {
        require_admin(&env)?;
        env.deployer()
            .update_current_contract(ContractExecutable::Wasm(new_wasm_hash));
        Ok(())
    }

    /// Registers or updates an academy, supplier or verifier. An address may hold only one role;
    /// switching roles requires deactivating the old one first.
    pub fn set_role(
        env: Env,
        account: Address,
        role: Role,
        categories: u32,
        metadata_hash: BytesN<32>,
    ) -> Result<(), Error> {
        let admin = require_admin(&env)?;
        if account == admin {
            return Err(Error::AdminCannotHoldRole);
        }
        if let Some(existing) = storage::role(&env, &account) {
            if existing.active && existing.role != role {
                return Err(Error::RoleConflict);
            }
        }
        match role {
            Role::Supplier => {
                if categories == 0 || categories & !ALL_CATEGORIES != 0 {
                    return Err(Error::InvalidConfig);
                }
            }
            _ => {
                if categories != 0 {
                    return Err(Error::InvalidConfig);
                }
            }
        }
        let info = RoleInfo {
            role,
            categories,
            active: true,
            metadata_hash: metadata_hash.clone(),
        };
        storage::set_role(&env, &account, &info);
        storage::bump_instance(&env);
        events::RoleSet {
            account,
            role,
            categories,
            active: true,
            metadata_hash,
        }
        .publish(&env);
        Ok(())
    }

    pub fn deactivate_role(env: Env, account: Address) -> Result<(), Error> {
        require_admin(&env)?;
        let mut info = storage::role(&env, &account).ok_or(Error::RoleNotFound)?;
        info.active = false;
        storage::set_role(&env, &account, &info);
        events::RoleSet {
            account,
            role: info.role,
            categories: info.categories,
            active: false,
            metadata_hash: info.metadata_hash,
        }
        .publish(&env);
        Ok(())
    }

    // ---- players ----------------------------------------------------------------------------

    /// Academy registers a player by commitment only. Returns the player id.
    pub fn register_player(
        env: Env,
        academy: Address,
        profile_hash: BytesN<32>,
        is_minor: bool,
    ) -> Result<u64, Error> {
        require_not_paused(&env)?;
        academy.require_auth();
        expect_role(&env, &academy, Role::Academy)?;
        let id = storage::next_id(&env, DataKey::NextPlayerId)?;
        storage::set_player(
            &env,
            &Player {
                id,
                academy: academy.clone(),
                profile_hash: profile_hash.clone(),
                is_minor,
                verified_by: None,
                consent_hash: None,
            },
        );
        storage::bump_instance(&env);
        events::PlayerRegistered {
            player_id: id,
            academy,
            profile_hash,
            is_minor,
        }
        .publish(&env);
        Ok(id)
    }

    /// Replacing the profile commitment voids the previous verification.
    pub fn update_player_profile(
        env: Env,
        academy: Address,
        player_id: u64,
        profile_hash: BytesN<32>,
        is_minor: bool,
    ) -> Result<(), Error> {
        require_not_paused(&env)?;
        academy.require_auth();
        expect_role(&env, &academy, Role::Academy)?;
        let mut player = storage::player(&env, player_id)?;
        if player.academy != academy {
            return Err(Error::NotFundAcademy);
        }
        player.profile_hash = profile_hash.clone();
        player.is_minor = is_minor;
        player.verified_by = None;
        player.consent_hash = None;
        storage::set_player(&env, &player);
        events::PlayerRegistered {
            player_id,
            academy,
            profile_hash,
            is_minor,
        }
        .publish(&env);
        Ok(())
    }

    /// An independent verifier confirms, off-chain and privately, that the player's identity
    /// matches the committed profile and, for minors, that a guardian has consented.
    pub fn verify_player(
        env: Env,
        verifier: Address,
        player_id: u64,
        consent_hash: Option<BytesN<32>>,
    ) -> Result<(), Error> {
        require_not_paused(&env)?;
        verifier.require_auth();
        expect_role(&env, &verifier, Role::Verifier)?;
        let mut player = storage::player(&env, player_id)?;
        if player.verified_by.is_some() {
            return Err(Error::PlayerAlreadyVerified);
        }
        if player.academy == verifier {
            return Err(Error::Unauthorized);
        }
        if player.is_minor && consent_hash.is_none() {
            return Err(Error::ConsentRequired);
        }
        let has_consent = consent_hash.is_some();
        player.verified_by = Some(verifier.clone());
        player.consent_hash = consent_hash;
        storage::set_player(&env, &player);
        events::PlayerVerified {
            player_id,
            verifier,
            has_consent,
        }
        .publish(&env);
        Ok(())
    }

    // ---- funds ------------------------------------------------------------------------------

    pub fn create_fund(
        env: Env,
        academy: Address,
        player_id: u64,
        category: Category,
        target: i128,
        metadata_hash: BytesN<32>,
    ) -> Result<u64, Error> {
        require_not_paused(&env)?;
        academy.require_auth();
        expect_role(&env, &academy, Role::Academy)?;
        if target <= 0 {
            return Err(Error::InvalidAmount);
        }
        let player = storage::player(&env, player_id)?;
        if player.academy != academy {
            return Err(Error::NotFundAcademy);
        }
        if player.verified_by.is_none() {
            return Err(Error::PlayerNotVerified);
        }
        if player.is_minor && player.consent_hash.is_none() {
            return Err(Error::ConsentRequired);
        }
        let id = storage::next_id(&env, DataKey::NextFundId)?;
        storage::set_fund(
            &env,
            &Fund {
                id,
                player_id,
                academy: academy.clone(),
                category,
                target,
                raised: 0,
                committed: 0,
                released: 0,
                refunded: 0,
                status: FundStatus::Open,
                sponsor_count: 0,
                refund_count: 0,
                request_count: 0,
                metadata_hash: metadata_hash.clone(),
            },
        );
        storage::bump_instance(&env);
        events::FundCreated {
            fund_id: id,
            player_id,
            academy,
            category,
            target,
            metadata_hash,
        }
        .publish(&env);
        Ok(id)
    }

    /// Stops new contributions. The existing balance stays purpose-locked and spendable.
    pub fn close_fund(env: Env, academy: Address, fund_id: u64) -> Result<(), Error> {
        academy.require_auth();
        let mut fund = storage::fund(&env, fund_id)?;
        if fund.academy != academy {
            return Err(Error::NotFundAcademy);
        }
        if fund.status != FundStatus::Open {
            return Err(Error::FundNotOpen);
        }
        fund.status = FundStatus::Closed;
        storage::set_fund(&env, &fund);
        events::FundStatusChanged {
            fund_id,
            status: fund.status as u32,
        }
        .publish(&env);
        Ok(())
    }

    /// The fund's academy or the admin cancels a fund. Unspent money becomes refundable to
    /// sponsors pro rata. Requires no money reserved by open requests.
    pub fn cancel_fund(env: Env, caller: Address, fund_id: u64) -> Result<(), Error> {
        caller.require_auth();
        let mut fund = storage::fund(&env, fund_id)?;
        let admin = storage::admin(&env)?;
        if caller != fund.academy && caller != admin {
            return Err(Error::Unauthorized);
        }
        if fund.status == FundStatus::Cancelled {
            return Err(Error::FundCancelled);
        }
        if fund.committed != 0 {
            return Err(Error::FundHasCommitments);
        }
        fund.status = FundStatus::Cancelled;
        storage::set_fund(&env, &fund);
        events::FundStatusChanged {
            fund_id,
            status: fund.status as u32,
        }
        .publish(&env);
        Ok(())
    }

    /// A sponsor pays USDC into a purpose-locked fund.
    pub fn contribute(env: Env, sponsor: Address, fund_id: u64, amount: i128) -> Result<(), Error> {
        require_not_paused(&env)?;
        sponsor.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let mut fund = storage::fund(&env, fund_id)?;
        if fund.status != FundStatus::Open {
            return Err(Error::FundNotOpen);
        }
        let raised = add(fund.raised, amount)?;
        if raised > fund.target {
            return Err(Error::FundTargetExceeded);
        }

        token::Client::new(&env, &storage::token(&env)?).transfer(
            &sponsor,
            env.current_contract_address(),
            &amount,
        );

        let previous = storage::contribution(&env, fund_id, &sponsor);
        let mut passport = storage::passport(&env, &sponsor);
        if previous == 0 {
            fund.sponsor_count = inc(fund.sponsor_count, 1)?;
            passport.funds_supported = inc(passport.funds_supported, 1)?;
            // Only payments released after this contribution count toward the passport.
            let releases = storage::fund_releases(&env, fund_id);
            storage::set_passport_cursor(&env, &sponsor, fund_id, releases.len());
        }
        if !storage::has_supported_player(&env, &sponsor, fund.player_id) {
            storage::mark_supported_player(&env, &sponsor, fund.player_id);
            passport.players_supported = inc(passport.players_supported, 1)?;
        }
        passport.total_contributed = add(passport.total_contributed, amount)?;
        storage::set_passport(&env, &sponsor, &passport);
        storage::set_contribution(&env, fund_id, &sponsor, add(previous, amount)?);

        fund.raised = raised;
        storage::set_fund(&env, &fund);
        storage::bump_instance(&env);
        events::Contributed {
            fund_id,
            sponsor,
            amount,
            fund_raised: raised,
        }
        .publish(&env);
        Ok(())
    }

    /// Pro-rata refund of a cancelled fund's unspent balance. The last sponsor to claim receives
    /// any rounding remainder so the fund settles exactly to zero.
    pub fn claim_refund(env: Env, sponsor: Address, fund_id: u64) -> Result<i128, Error> {
        sponsor.require_auth();
        let mut fund = storage::fund(&env, fund_id)?;
        if fund.status != FundStatus::Cancelled {
            return Err(Error::FundNotCancelled);
        }
        let contributed = storage::contribution(&env, fund_id, &sponsor);
        if contributed == 0 {
            return Err(Error::NotSponsor);
        }
        if storage::is_refunded(&env, fund_id, &sponsor) {
            return Err(Error::AlreadyRefunded);
        }
        let pool = sub(fund.raised, fund.released)?;
        let share = if fund.refund_count + 1 == fund.sponsor_count {
            sub(pool, fund.refunded)?
        } else {
            contributed
                .checked_mul(pool)
                .ok_or(Error::Overflow)?
                .checked_div(fund.raised)
                .ok_or(Error::Overflow)?
        };

        storage::mark_refunded(&env, fund_id, &sponsor);
        fund.refund_count = inc(fund.refund_count, 1)?;
        fund.refunded = add(fund.refunded, share)?;
        storage::set_fund(&env, &fund);

        if share > 0 {
            token::Client::new(&env, &storage::token(&env)?).transfer(
                &env.current_contract_address(),
                &sponsor,
                &share,
            );
            let mut passport = storage::passport(&env, &sponsor);
            passport.total_refunded = add(passport.total_refunded, share)?;
            storage::set_passport(&env, &sponsor, &passport);
        }
        events::RefundClaimed {
            fund_id,
            sponsor,
            amount: share,
        }
        .publish(&env);
        Ok(share)
    }

    // ---- purchase requests ------------------------------------------------------------------

    /// Academy asks to pay `supplier` from a fund. The amount is reserved immediately.
    pub fn submit_request(
        env: Env,
        academy: Address,
        fund_id: u64,
        supplier: Address,
        amount: i128,
        units: u32,
        details_hash: BytesN<32>,
    ) -> Result<u64, Error> {
        require_not_paused(&env)?;
        academy.require_auth();
        expect_role(&env, &academy, Role::Academy)?;
        let mut fund = storage::fund(&env, fund_id)?;
        if fund.academy != academy {
            return Err(Error::NotFundAcademy);
        }
        if fund.status == FundStatus::Cancelled {
            return Err(Error::FundCancelled);
        }
        let supplier_info = expect_role(&env, &supplier, Role::Supplier)?;
        if supplier_info.categories & fund.category.bit() == 0 {
            return Err(Error::SupplierCategoryMismatch);
        }
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        if amount > fund.available() {
            return Err(Error::InsufficientAvailable);
        }
        if fund.request_count >= MAX_REQUESTS_PER_FUND {
            return Err(Error::TooManyRequests);
        }

        fund.committed = add(fund.committed, amount)?;
        fund.request_count += 1;
        storage::set_fund(&env, &fund);

        let id = storage::next_id(&env, DataKey::NextRequestId)?;
        storage::set_request(
            &env,
            &PurchaseRequest {
                id,
                fund_id,
                academy: academy.clone(),
                supplier: supplier.clone(),
                amount,
                units,
                category: fund.category,
                details_hash: details_hash.clone(),
                invoice_hash: None,
                approvals: 0,
                status: RequestStatus::AwaitingInvoice,
                releasable_at: 0,
                created_at: env.ledger().timestamp(),
            },
        );
        storage::bump_instance(&env);
        events::RequestSubmitted {
            request_id: id,
            fund_id,
            academy,
            supplier,
            amount,
            units,
            details_hash,
        }
        .publish(&env);
        Ok(id)
    }

    /// The supplier named on the request commits to its invoice.
    pub fn attach_invoice(
        env: Env,
        supplier: Address,
        request_id: u64,
        invoice_hash: BytesN<32>,
    ) -> Result<(), Error> {
        require_not_paused(&env)?;
        supplier.require_auth();
        expect_role(&env, &supplier, Role::Supplier)?;
        let mut req = storage::request(&env, request_id)?;
        if req.supplier != supplier {
            return Err(Error::NotRequestSupplier);
        }
        if req.status != RequestStatus::AwaitingInvoice {
            return Err(Error::InvalidRequestState);
        }
        req.invoice_hash = Some(invoice_hash.clone());
        req.status = RequestStatus::AwaitingApproval;
        storage::set_request(&env, &req);
        events::InvoiceAttached {
            request_id,
            supplier: supplier.clone(),
            invoice_hash,
        }
        .publish(&env);
        emit_request_status(&env, &req, &supplier, None);
        Ok(())
    }

    /// An independent verifier approves. Reaching the threshold starts the dispute window.
    pub fn approve_request(env: Env, verifier: Address, request_id: u64) -> Result<(), Error> {
        require_not_paused(&env)?;
        verifier.require_auth();
        expect_role(&env, &verifier, Role::Verifier)?;
        let mut req = storage::request(&env, request_id)?;
        if verifier == req.academy || verifier == req.supplier {
            return Err(Error::Unauthorized);
        }
        if req.status != RequestStatus::AwaitingApproval {
            return Err(Error::InvalidRequestState);
        }
        if storage::has_approved(&env, request_id, &verifier) {
            return Err(Error::AlreadyApproved);
        }
        storage::mark_approved(&env, request_id, &verifier);
        req.approvals = inc(req.approvals, 1)?;
        events::RequestApproved {
            request_id,
            verifier: verifier.clone(),
            approvals: req.approvals,
        }
        .publish(&env);

        let config = storage::config(&env)?;
        if req.approvals >= config.verifier_threshold {
            req.status = RequestStatus::Approved;
            req.releasable_at = env
                .ledger()
                .timestamp()
                .checked_add(config.dispute_window_secs)
                .ok_or(Error::Overflow)?;
            emit_request_status(&env, &req, &verifier, None);
        }
        storage::set_request(&env, &req);
        Ok(())
    }

    /// Any active verifier can reject a request before approval completes.
    pub fn reject_request(
        env: Env,
        verifier: Address,
        request_id: u64,
        reason_hash: BytesN<32>,
    ) -> Result<(), Error> {
        verifier.require_auth();
        expect_role(&env, &verifier, Role::Verifier)?;
        let mut req = storage::request(&env, request_id)?;
        if verifier == req.academy || verifier == req.supplier {
            return Err(Error::Unauthorized);
        }
        if !matches!(
            req.status,
            RequestStatus::AwaitingInvoice | RequestStatus::AwaitingApproval
        ) {
            return Err(Error::InvalidRequestState);
        }
        req.status = RequestStatus::Rejected;
        storage::set_request(&env, &req);
        uncommit(&env, &req)?;
        emit_request_status(&env, &req, &verifier, Some(reason_hash));
        Ok(())
    }

    /// The requesting academy withdraws its own request before payment.
    pub fn cancel_request(env: Env, academy: Address, request_id: u64) -> Result<(), Error> {
        academy.require_auth();
        let mut req = storage::request(&env, request_id)?;
        if req.academy != academy {
            return Err(Error::NotFundAcademy);
        }
        if !matches!(
            req.status,
            RequestStatus::AwaitingInvoice
                | RequestStatus::AwaitingApproval
                | RequestStatus::Approved
        ) {
            return Err(Error::InvalidRequestState);
        }
        req.status = RequestStatus::Cancelled;
        storage::set_request(&env, &req);
        uncommit(&env, &req)?;
        emit_request_status(&env, &req, &academy, None);
        Ok(())
    }

    // ---- disputes ---------------------------------------------------------------------------

    /// A sponsor of the fund, an active verifier or the admin freezes an approved request during
    /// its dispute window. Allowed while paused.
    pub fn open_dispute(
        env: Env,
        caller: Address,
        request_id: u64,
        reason_hash: BytesN<32>,
    ) -> Result<u64, Error> {
        caller.require_auth();
        let mut req = storage::request(&env, request_id)?;
        if req.status != RequestStatus::Approved {
            return Err(Error::InvalidRequestState);
        }
        if env.ledger().timestamp() >= req.releasable_at {
            return Err(Error::DisputeWindowClosed);
        }
        let eligible = caller == storage::admin(&env)?
            || expect_role(&env, &caller, Role::Verifier).is_ok()
            || storage::contribution(&env, req.fund_id, &caller) > 0;
        if !eligible {
            return Err(Error::NotEligibleToDispute);
        }

        let id = storage::next_id(&env, DataKey::NextDisputeId)?;
        storage::set_dispute(
            &env,
            &Dispute {
                id,
                request_id,
                opened_by: caller.clone(),
                reason_hash: reason_hash.clone(),
                resolved: false,
                upheld: false,
                resolution_hash: None,
                opened_at: env.ledger().timestamp(),
            },
        );
        req.status = RequestStatus::Disputed;
        storage::set_request(&env, &req);
        storage::bump_instance(&env);
        events::DisputeOpened {
            dispute_id: id,
            request_id,
            opened_by: caller.clone(),
            reason_hash: reason_hash.clone(),
        }
        .publish(&env);
        emit_request_status(&env, &req, &caller, Some(reason_hash));
        Ok(id)
    }

    /// The admin (protocol arbiter) decides a dispute. Upheld: the request is rejected and the
    /// money returns to the fund. Dismissed: the request is releasable immediately.
    pub fn resolve_dispute(
        env: Env,
        dispute_id: u64,
        upheld: bool,
        resolution_hash: BytesN<32>,
    ) -> Result<(), Error> {
        let admin = require_admin(&env)?;
        let mut dispute = storage::dispute(&env, dispute_id)?;
        if dispute.resolved {
            return Err(Error::DisputeAlreadyResolved);
        }
        let mut req = storage::request(&env, dispute.request_id)?;
        if req.status != RequestStatus::Disputed {
            return Err(Error::InvalidRequestState);
        }
        dispute.resolved = true;
        dispute.upheld = upheld;
        dispute.resolution_hash = Some(resolution_hash.clone());
        storage::set_dispute(&env, &dispute);

        if upheld {
            req.status = RequestStatus::Rejected;
            storage::set_request(&env, &req);
            uncommit(&env, &req)?;
        } else {
            req.status = RequestStatus::Approved;
            req.releasable_at = env.ledger().timestamp();
            storage::set_request(&env, &req);
        }
        events::DisputeResolved {
            dispute_id,
            request_id: req.id,
            upheld,
            resolution_hash: resolution_hash.clone(),
        }
        .publish(&env);
        emit_request_status(&env, &req, &admin, Some(resolution_hash));
        Ok(())
    }

    // ---- release ----------------------------------------------------------------------------

    /// Pays the supplier once a request is approved and its dispute window has passed.
    /// Permissionless: anyone may trigger it, the destination is fixed.
    pub fn release(env: Env, request_id: u64) -> Result<(), Error> {
        require_not_paused(&env)?;
        let mut req = storage::request(&env, request_id)?;
        if req.status != RequestStatus::Approved {
            return Err(Error::InvalidRequestState);
        }
        if env.ledger().timestamp() < req.releasable_at {
            return Err(Error::DisputeWindowOpen);
        }
        let invoice_hash = req.invoice_hash.clone().ok_or(Error::InvalidRequestState)?;
        let mut fund = storage::fund(&env, req.fund_id)?;

        req.status = RequestStatus::Released;
        storage::set_request(&env, &req);
        fund.committed = sub(fund.committed, req.amount)?;
        fund.released = add(fund.released, req.amount)?;
        storage::set_fund(&env, &fund);
        let mut releases = storage::fund_releases(&env, fund.id);
        releases.push_back(req.id);
        storage::set_fund_releases(&env, fund.id, &releases);

        token::Client::new(&env, &storage::token(&env)?).transfer(
            &env.current_contract_address(),
            &req.supplier,
            &req.amount,
        );

        events::PaymentReleased {
            request_id,
            fund_id: fund.id,
            supplier: req.supplier.clone(),
            amount: req.amount,
            invoice_hash,
        }
        .publish(&env);
        emit_request_status(&env, &req, &env.current_contract_address(), None);
        Ok(())
    }

    // ---- impact passport --------------------------------------------------------------------

    /// Credits a sponsor's passport with payments released from a fund since their last sync.
    /// Permissionless and idempotent; returns how many releases were newly counted.
    pub fn sync_passport(env: Env, sponsor: Address, fund_id: u64) -> Result<u32, Error> {
        if storage::contribution(&env, fund_id, &sponsor) == 0 {
            return Err(Error::NotSponsor);
        }
        let releases = storage::fund_releases(&env, fund_id);
        let cursor = storage::passport_cursor(&env, &sponsor, fund_id);
        let total = releases.len();
        if cursor >= total {
            return Ok(0);
        }
        let mut passport = storage::passport(&env, &sponsor);
        for i in cursor..total {
            let req = storage::request(&env, releases.get_unchecked(i))?;
            match req.category {
                Category::Equipment => {
                    passport.equipment_purchases_verified =
                        inc(passport.equipment_purchases_verified, 1)?
                }
                Category::Training => {
                    passport.training_sessions_funded =
                        inc(passport.training_sessions_funded, req.units)?
                }
                Category::Travel | Category::Trial => {
                    passport.trial_journeys_funded = inc(passport.trial_journeys_funded, 1)?
                }
                Category::Medical | Category::Education => {
                    passport.other_purchases_verified = inc(passport.other_purchases_verified, 1)?
                }
            }
        }
        storage::set_passport(&env, &sponsor, &passport);
        storage::set_passport_cursor(&env, &sponsor, fund_id, total);
        let newly_counted = total - cursor;
        events::PassportSynced {
            sponsor,
            fund_id,
            newly_counted,
        }
        .publish(&env);
        Ok(newly_counted)
    }

    // ---- proof-of-progress ------------------------------------------------------------------

    pub fn propose_milestone(
        env: Env,
        academy: Address,
        player_id: u64,
        kind: MilestoneKind,
        evidence_hash: BytesN<32>,
    ) -> Result<u64, Error> {
        require_not_paused(&env)?;
        academy.require_auth();
        expect_role(&env, &academy, Role::Academy)?;
        let player = storage::player(&env, player_id)?;
        if player.academy != academy {
            return Err(Error::NotFundAcademy);
        }
        if player.verified_by.is_none() {
            return Err(Error::PlayerNotVerified);
        }
        let id = storage::next_id(&env, DataKey::NextMilestoneId)?;
        storage::set_milestone(
            &env,
            &Milestone {
                id,
                player_id,
                academy: academy.clone(),
                kind,
                evidence_hash: evidence_hash.clone(),
                status: MilestoneStatus::Pending,
                verifier: None,
                created_at: env.ledger().timestamp(),
                decided_at: 0,
            },
        );
        storage::bump_instance(&env);
        events::MilestoneProposed {
            milestone_id: id,
            player_id,
            academy,
            kind,
            evidence_hash,
        }
        .publish(&env);
        Ok(id)
    }

    pub fn decide_milestone(
        env: Env,
        verifier: Address,
        milestone_id: u64,
        approve: bool,
        reason_hash: Option<BytesN<32>>,
    ) -> Result<(), Error> {
        require_not_paused(&env)?;
        verifier.require_auth();
        expect_role(&env, &verifier, Role::Verifier)?;
        let mut m = storage::milestone(&env, milestone_id)?;
        if m.academy == verifier {
            return Err(Error::Unauthorized);
        }
        if m.status != MilestoneStatus::Pending {
            return Err(Error::InvalidMilestoneState);
        }
        m.status = if approve {
            MilestoneStatus::Verified
        } else {
            MilestoneStatus::Rejected
        };
        m.verifier = Some(verifier.clone());
        m.decided_at = env.ledger().timestamp();
        storage::set_milestone(&env, &m);
        events::MilestoneDecided {
            milestone_id,
            verifier,
            status: m.status as u32,
            reason_hash,
        }
        .publish(&env);
        Ok(())
    }

    // ---- views ------------------------------------------------------------------------------

    pub fn admin(env: Env) -> Result<Address, Error> {
        storage::admin(&env)
    }

    pub fn token(env: Env) -> Result<Address, Error> {
        storage::token(&env)
    }

    pub fn config(env: Env) -> Result<Config, Error> {
        storage::config(&env)
    }

    pub fn paused(env: Env) -> bool {
        storage::is_paused(&env)
    }

    pub fn role(env: Env, account: Address) -> Option<RoleInfo> {
        storage::role(&env, &account)
    }

    pub fn player(env: Env, player_id: u64) -> Result<Player, Error> {
        storage::player(&env, player_id)
    }

    pub fn fund(env: Env, fund_id: u64) -> Result<Fund, Error> {
        storage::fund(&env, fund_id)
    }

    pub fn contribution(env: Env, fund_id: u64, sponsor: Address) -> i128 {
        storage::contribution(&env, fund_id, &sponsor)
    }

    pub fn fund_releases(env: Env, fund_id: u64) -> Vec<u64> {
        storage::fund_releases(&env, fund_id)
    }

    pub fn request(env: Env, request_id: u64) -> Result<PurchaseRequest, Error> {
        storage::request(&env, request_id)
    }

    pub fn dispute(env: Env, dispute_id: u64) -> Result<Dispute, Error> {
        storage::dispute(&env, dispute_id)
    }

    pub fn milestone(env: Env, milestone_id: u64) -> Result<Milestone, Error> {
        storage::milestone(&env, milestone_id)
    }

    pub fn passport(env: Env, sponsor: Address) -> Passport {
        storage::passport(&env, &sponsor)
    }
}
