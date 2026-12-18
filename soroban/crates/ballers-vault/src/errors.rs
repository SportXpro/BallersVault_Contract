use soroban_sdk::contracterror;

/// Every failure the contract can return. Codes are part of the public interface: the backend and
/// web app map them to messages, so never renumber an existing variant.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    Unauthorized = 3,
    Paused = 4,
    InvalidAmount = 5,
    InvalidConfig = 6,
    /// The address already holds a different role. One address, one role, so an academy can
    /// never also be the verifier or supplier on its own requests.
    RoleConflict = 7,
    RoleNotFound = 8,
    WrongRole = 9,
    AdminCannotHoldRole = 10,
    PlayerNotFound = 11,
    PlayerNotVerified = 12,
    /// A player under 18 needs a recorded guardian-consent commitment.
    ConsentRequired = 13,
    PlayerAlreadyVerified = 14,
    FundNotFound = 15,
    FundNotOpen = 16,
    FundTargetExceeded = 17,
    FundCancelled = 18,
    FundHasCommitments = 19,
    InsufficientAvailable = 20,
    SupplierCategoryMismatch = 21,
    TooManyRequests = 22,
    RequestNotFound = 23,
    InvalidRequestState = 24,
    AlreadyApproved = 25,
    DisputeWindowClosed = 26,
    DisputeWindowOpen = 27,
    NotEligibleToDispute = 28,
    DisputeNotFound = 29,
    DisputeAlreadyResolved = 30,
    NotSponsor = 31,
    AlreadyRefunded = 32,
    NothingToRefund = 33,
    MilestoneNotFound = 34,
    InvalidMilestoneState = 35,
    NoPendingAdmin = 36,
    Overflow = 37,
    NotFundAcademy = 38,
    NotRequestSupplier = 39,
    FundNotCancelled = 40,
}
