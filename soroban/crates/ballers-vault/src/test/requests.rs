use soroban_sdk::testutils::Address as _;
use soroban_sdk::Address;

use super::*;
use crate::{Error, RequestStatus, Role};

#[test]
fn boots_purchase_end_to_end() {
    let w = world();
    let fund = w.funded_equipment();

    let req = w.vault.submit_request(
        &w.academy,
        &fund,
        &w.supplier,
        &(80 * USDC),
        &1,
        &h(&w.env, 20),
    );
    assert_eq!(w.vault.fund(&fund).committed, 80 * USDC);
    assert_eq!(w.vault.request(&req).status, RequestStatus::AwaitingInvoice);

    w.vault.attach_invoice(&w.supplier, &req, &h(&w.env, 21));
    assert_eq!(
        w.vault.request(&req).status,
        RequestStatus::AwaitingApproval
    );

    w.vault.approve_request(&w.v1, &req);
    // One verifier is not enough at threshold 2.
    assert_eq!(
        w.vault.request(&req).status,
        RequestStatus::AwaitingApproval
    );
    w.vault.approve_request(&w.v2, &req);
    let r = w.vault.request(&req);
    assert_eq!(r.status, RequestStatus::Approved);
    assert_eq!(r.releasable_at, 1_000_000 + WINDOW);

    assert_eq!(w.vault.try_release(&req), Err(Ok(Error::DisputeWindowOpen)));
    w.advance(WINDOW);
    w.vault.release(&req);

    assert_eq!(w.balance(&w.supplier), 80 * USDC);
    assert_eq!(w.balance(&w.vault.address), 20 * USDC);
    let f = w.vault.fund(&fund);
    assert_eq!(
        (f.committed, f.released, f.available()),
        (0, 80 * USDC, 20 * USDC)
    );
    assert_eq!(w.vault.request(&req).status, RequestStatus::Released);
    assert_eq!(
        w.vault.try_release(&req),
        Err(Ok(Error::InvalidRequestState))
    );
}

#[test]
fn money_never_goes_to_academy_or_unapproved_payee() {
    let w = world();
    let fund = w.funded_equipment();
    // The academy cannot name itself (or any non-supplier) as payee.
    assert_eq!(
        w.vault
            .try_submit_request(&w.academy, &fund, &w.academy, &USDC, &1, &h(&w.env, 1)),
        Err(Ok(Error::WrongRole))
    );
    let random = Address::generate(&w.env);
    assert_eq!(
        w.vault
            .try_submit_request(&w.academy, &fund, &random, &USDC, &1, &h(&w.env, 1)),
        Err(Ok(Error::RoleNotFound))
    );
}

#[test]
fn purpose_lock_enforces_supplier_category() {
    let w = world();
    let fund = w.funded_equipment();
    // coach_supplier is approved for training/travel/trials, not equipment.
    assert_eq!(
        w.vault.try_submit_request(
            &w.academy,
            &fund,
            &w.coach_supplier,
            &USDC,
            &1,
            &h(&w.env, 1)
        ),
        Err(Ok(Error::SupplierCategoryMismatch))
    );
}

#[test]
fn cannot_reserve_more_than_available() {
    let w = world();
    let fund = w.funded_equipment();
    w.invoiced_request(fund, 70 * USDC);
    assert_eq!(
        w.vault.try_submit_request(
            &w.academy,
            &fund,
            &w.supplier,
            &(31 * USDC),
            &1,
            &h(&w.env, 1)
        ),
        Err(Ok(Error::InsufficientAvailable))
    );
}

#[test]
fn only_the_named_supplier_attaches_the_invoice() {
    let w = world();
    let fund = w.funded_equipment();
    let req = w
        .vault
        .submit_request(&w.academy, &fund, &w.supplier, &USDC, &1, &h(&w.env, 1));
    assert_eq!(
        w.vault
            .try_attach_invoice(&w.coach_supplier, &req, &h(&w.env, 2)),
        Err(Ok(Error::NotRequestSupplier))
    );
    // Verifiers cannot approve before an invoice exists.
    assert_eq!(
        w.vault.try_approve_request(&w.v1, &req),
        Err(Ok(Error::InvalidRequestState))
    );
}

#[test]
fn a_verifier_counts_once_and_academy_cannot_approve() {
    let w = world();
    let fund = w.funded_equipment();
    let req = w.invoiced_request(fund, USDC);
    w.vault.approve_request(&w.v1, &req);
    assert_eq!(
        w.vault.try_approve_request(&w.v1, &req),
        Err(Ok(Error::AlreadyApproved))
    );
    assert_eq!(
        w.vault.try_approve_request(&w.academy, &req),
        Err(Ok(Error::WrongRole))
    );
    assert_eq!(
        w.vault.try_approve_request(&w.supplier, &req),
        Err(Ok(Error::WrongRole))
    );
}

#[test]
fn deactivated_verifier_cannot_approve() {
    let w = world();
    let fund = w.funded_equipment();
    let req = w.invoiced_request(fund, USDC);
    w.vault.deactivate_role(&w.v1);
    assert_eq!(
        w.vault.try_approve_request(&w.v1, &req),
        Err(Ok(Error::RoleNotFound))
    );
}

#[test]
fn rejection_and_cancellation_return_reserved_money() {
    let w = world();
    let fund = w.funded_equipment();
    let r1 = w.invoiced_request(fund, 30 * USDC);
    w.vault.reject_request(&w.v1, &r1, &h(&w.env, 5));
    assert_eq!(w.vault.request(&r1).status, RequestStatus::Rejected);
    let r2 = w.approved_request(fund, 40 * USDC);
    w.vault.cancel_request(&w.academy, &r2);
    assert_eq!(w.vault.request(&r2).status, RequestStatus::Cancelled);
    let f = w.vault.fund(&fund);
    assert_eq!((f.committed, f.available()), (0, 100 * USDC));
    assert_eq!(
        w.vault.try_cancel_request(&w.other_academy, &r2),
        Err(Ok(Error::NotFundAcademy))
    );
}

#[test]
fn single_verifier_threshold_still_needs_two_parties() {
    let w = world();
    w.vault.set_config(&1, &0);
    let fund = w.funded_equipment();
    let req = w.invoiced_request(fund, USDC);
    // Academy submitted (party 1); one independent verifier (party 2) completes approval.
    w.vault.approve_request(&w.v1, &req);
    w.vault.release(&req);
    assert_eq!(w.balance(&w.supplier), USDC);
}

#[test]
fn request_count_is_bounded_per_fund() {
    let w = world();
    let fund = w.fund(crate::Category::Equipment, 1_000 * USDC);
    w.vault.contribute(&w.sponsor_a, &fund, &(1_000 * USDC));
    for _ in 0..crate::storage::MAX_REQUESTS_PER_FUND {
        let r = w
            .vault
            .submit_request(&w.academy, &fund, &w.supplier, &1, &1, &h(&w.env, 1));
        w.vault.cancel_request(&w.academy, &r);
    }
    assert_eq!(
        w.vault
            .try_submit_request(&w.academy, &fund, &w.supplier, &1, &1, &h(&w.env, 1)),
        Err(Ok(Error::TooManyRequests))
    );
}

#[test]
fn deactivated_supplier_cannot_be_paid_new_requests() {
    let w = world();
    let fund = w.funded_equipment();
    w.vault.deactivate_role(&w.supplier);
    assert_eq!(
        w.vault
            .try_submit_request(&w.academy, &fund, &w.supplier, &USDC, &1, &h(&w.env, 1)),
        Err(Ok(Error::RoleNotFound))
    );
    let _ = Role::Supplier;
}
