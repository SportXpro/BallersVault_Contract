//! Every state change is announced with a `bv` topic first so the backend indexer can filter
//! server side. Event data uses the SDK's default map format; field names are the wire contract
//! the indexer (`BallersVault_Backend/src/indexer/decode.ts`) reads, so rename with care.

use soroban_sdk::{contractevent, Address, BytesN};

use crate::types::{Category, MilestoneKind, Role};

#[contractevent(topics = ["bv", "init"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Initialized {
    pub admin: Address,
    pub token: Address,
    pub verifier_threshold: u32,
    pub dispute_window_secs: u64,
}

#[contractevent(topics = ["bv", "config"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfigUpdated {
    pub verifier_threshold: u32,
    pub dispute_window_secs: u64,
}

#[contractevent(topics = ["bv", "paused"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PauseChanged {
    pub paused: bool,
}

#[contractevent(topics = ["bv", "admin"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminChanged {
    pub admin: Address,
}

#[contractevent(topics = ["bv", "role_set"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoleSet {
    #[topic]
    pub account: Address,
    pub role: Role,
    pub categories: u32,
    pub active: bool,
    pub metadata_hash: BytesN<32>,
}

#[contractevent(topics = ["bv", "player"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlayerRegistered {
    #[topic]
    pub player_id: u64,
    pub academy: Address,
    pub profile_hash: BytesN<32>,
    pub is_minor: bool,
}

#[contractevent(topics = ["bv", "player_ok"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlayerVerified {
    #[topic]
    pub player_id: u64,
    pub verifier: Address,
    pub has_consent: bool,
}

#[contractevent(topics = ["bv", "fund"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FundCreated {
    #[topic]
    pub fund_id: u64,
    pub player_id: u64,
    pub academy: Address,
    pub category: Category,
    pub target: i128,
    pub metadata_hash: BytesN<32>,
}

/// `status` is a `FundStatus` value.
#[contractevent(topics = ["bv", "fund_status"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FundStatusChanged {
    #[topic]
    pub fund_id: u64,
    pub status: u32,
}

#[contractevent(topics = ["bv", "contribute"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Contributed {
    #[topic]
    pub fund_id: u64,
    #[topic]
    pub sponsor: Address,
    pub amount: i128,
    pub fund_raised: i128,
}

#[contractevent(topics = ["bv", "request"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestSubmitted {
    #[topic]
    pub request_id: u64,
    pub fund_id: u64,
    pub academy: Address,
    pub supplier: Address,
    pub amount: i128,
    pub units: u32,
    pub details_hash: BytesN<32>,
}

#[contractevent(topics = ["bv", "invoice"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InvoiceAttached {
    #[topic]
    pub request_id: u64,
    pub supplier: Address,
    pub invoice_hash: BytesN<32>,
}

#[contractevent(topics = ["bv", "approve"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestApproved {
    #[topic]
    pub request_id: u64,
    pub verifier: Address,
    pub approvals: u32,
}

/// `status` is a `RequestStatus` value; `releasable_at` is non-zero once approved.
#[contractevent(topics = ["bv", "request_status"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestStatusChanged {
    #[topic]
    pub request_id: u64,
    pub status: u32,
    pub releasable_at: u64,
    pub actor: Address,
    pub reason_hash: Option<BytesN<32>>,
}

#[contractevent(topics = ["bv", "dispute"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DisputeOpened {
    #[topic]
    pub dispute_id: u64,
    pub request_id: u64,
    pub opened_by: Address,
    pub reason_hash: BytesN<32>,
}

#[contractevent(topics = ["bv", "dispute_resolved"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DisputeResolved {
    #[topic]
    pub dispute_id: u64,
    pub request_id: u64,
    pub upheld: bool,
    pub resolution_hash: BytesN<32>,
}

/// The verifiable receipt a sponsor sees: purpose-locked money reached an approved supplier.
#[contractevent(topics = ["bv", "released"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaymentReleased {
    #[topic]
    pub request_id: u64,
    pub fund_id: u64,
    pub supplier: Address,
    pub amount: i128,
    pub invoice_hash: BytesN<32>,
}

#[contractevent(topics = ["bv", "refund"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RefundClaimed {
    #[topic]
    pub fund_id: u64,
    #[topic]
    pub sponsor: Address,
    pub amount: i128,
}

#[contractevent(topics = ["bv", "milestone"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MilestoneProposed {
    #[topic]
    pub milestone_id: u64,
    pub player_id: u64,
    pub academy: Address,
    pub kind: MilestoneKind,
    pub evidence_hash: BytesN<32>,
}

/// `status` is a `MilestoneStatus` value.
#[contractevent(topics = ["bv", "milestone_decided"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MilestoneDecided {
    #[topic]
    pub milestone_id: u64,
    pub verifier: Address,
    pub status: u32,
    pub reason_hash: Option<BytesN<32>>,
}

#[contractevent(topics = ["bv", "passport"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PassportSynced {
    #[topic]
    pub sponsor: Address,
    pub fund_id: u64,
    pub newly_counted: u32,
}
