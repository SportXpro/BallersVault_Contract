use soroban_sdk::{contracttype, Address, BytesN};

/// Off-chain roles registered by the protocol admin. An address holds at most one.
#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Role {
    Academy = 1,
    Supplier = 2,
    Verifier = 3,
}

/// What a fund may be spent on. A supplier is approved per category (bitmask of `1 << value`).
#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Category {
    Equipment = 0,
    Training = 1,
    Travel = 2,
    Trial = 3,
    Medical = 4,
    Education = 5,
}

impl Category {
    pub fn bit(self) -> u32 {
        1u32 << (self as u32)
    }
}

/// Bitmask covering every category; anything outside it is rejected.
pub const ALL_CATEGORIES: u32 = 0b11_1111;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoleInfo {
    pub role: Role,
    /// Supplier only: bitmask of allowed `Category` values. Zero for other roles.
    pub categories: u32,
    pub active: bool,
    /// sha256 of the off-chain registration record (legal name, KYB documents). Never the data.
    pub metadata_hash: BytesN<32>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Config {
    /// Independent verifier approvals needed on top of the academy's own submission.
    pub verifier_threshold: u32,
    /// Seconds an approved request waits for disputes before payment can be released.
    pub dispute_window_secs: u64,
}

/// A player is a pseudonymous id plus a commitment to the private off-chain record. No name,
/// birth date, address, school or document ever touches the ledger.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Player {
    pub id: u64,
    pub academy: Address,
    pub profile_hash: BytesN<32>,
    pub is_minor: bool,
    /// Set when an independent verifier has privately checked identity (and, for minors,
    /// guardian consent).
    pub verified_by: Option<Address>,
    /// Commitment to the guardian consent record. Required when `is_minor`.
    pub consent_hash: Option<BytesN<32>>,
}

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum FundStatus {
    /// Accepting contributions.
    Open = 0,
    /// No new contributions; existing balance can still be spent through verified requests.
    Closed = 1,
    /// Remaining balance returns to sponsors pro rata.
    Cancelled = 2,
}

/// A purpose-locked sponsorship pool for one player and one spending category.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Fund {
    pub id: u64,
    pub player_id: u64,
    pub academy: Address,
    pub category: Category,
    pub target: i128,
    pub raised: i128,
    /// Reserved by purchase requests that are not yet released or rejected.
    pub committed: i128,
    pub released: i128,
    pub refunded: i128,
    pub status: FundStatus,
    pub sponsor_count: u32,
    pub refund_count: u32,
    pub request_count: u32,
    /// sha256 of the off-chain fund description.
    pub metadata_hash: BytesN<32>,
}

impl Fund {
    /// Balance neither spent, reserved nor refunded.
    pub fn available(&self) -> i128 {
        self.raised - self.committed - self.released - self.refunded
    }
}

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum RequestStatus {
    AwaitingInvoice = 0,
    AwaitingApproval = 1,
    /// Approved by enough verifiers; inside or past the dispute window.
    Approved = 2,
    Disputed = 3,
    Released = 4,
    Rejected = 5,
    Cancelled = 6,
}

/// A request to pay an approved supplier from a fund.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PurchaseRequest {
    pub id: u64,
    pub fund_id: u64,
    pub academy: Address,
    pub supplier: Address,
    pub amount: i128,
    /// Countable units for impact reporting (pairs of boots, training sessions, journeys).
    pub units: u32,
    pub category: Category,
    /// sha256 of the off-chain request description.
    pub details_hash: BytesN<32>,
    /// sha256 of the supplier's invoice document.
    pub invoice_hash: Option<BytesN<32>>,
    pub approvals: u32,
    pub status: RequestStatus,
    /// Ledger timestamp from which `release` is allowed. Zero until approved.
    pub releasable_at: u64,
    pub created_at: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Dispute {
    pub id: u64,
    pub request_id: u64,
    pub opened_by: Address,
    pub reason_hash: BytesN<32>,
    pub resolved: bool,
    /// True when the arbiter agreed with the dispute and the request was rejected.
    pub upheld: bool,
    pub resolution_hash: Option<BytesN<32>>,
    pub opened_at: u64,
}

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum MilestoneKind {
    /// e.g. completed three months of academy training.
    TrainingBlock = 0,
    Tournament = 1,
    ProfessionalTrial = 2,
    ScoutingAssessment = 3,
}

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum MilestoneStatus {
    Pending = 0,
    Verified = 1,
    Rejected = 2,
}

/// A proof-of-progress attestation. The evidence (photos, scouting report) stays off-chain.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Milestone {
    pub id: u64,
    pub player_id: u64,
    pub academy: Address,
    pub kind: MilestoneKind,
    pub evidence_hash: BytesN<32>,
    pub status: MilestoneStatus,
    pub verifier: Option<Address>,
    pub created_at: u64,
    pub decided_at: u64,
}

/// Non-transferable record of a sponsor's verified impact. It has no transfer function, no
/// balance and no claim on any player's future earnings.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Passport {
    pub total_contributed: i128,
    pub total_refunded: i128,
    pub players_supported: u32,
    pub funds_supported: u32,
    pub equipment_purchases_verified: u32,
    pub training_sessions_funded: u32,
    pub trial_journeys_funded: u32,
    pub other_purchases_verified: u32,
}

impl Passport {
    pub fn empty() -> Self {
        Passport {
            total_contributed: 0,
            total_refunded: 0,
            players_supported: 0,
            funds_supported: 0,
            equipment_purchases_verified: 0,
            training_sessions_funded: 0,
            trial_journeys_funded: 0,
            other_purchases_verified: 0,
        }
    }
}
