use soroban_sdk::testutils::Address as _;
use soroban_sdk::Address;

use super::*;
use crate::{Error, RequestStatus};

#[test]
fn sponsor_dispute_upheld_returns_money_to_fund() {
    let w = world();
    let fund = w.funded_equipment();
    let req = w.approved_request(fund, 80 * USDC);
    let d = w.vault.open_dispute(&w.sponsor_a, &req, &h(&w.env, 40));
    assert_eq!(w.vault.request(&req).status, RequestStatus::Disputed);
    w.advance(WINDOW * 2);
    assert_eq!(
        w.vault.try_release(&req),
        Err(Ok(Error::InvalidRequestState))
    );

    w.vault.resolve_dispute(&d, &true, &h(&w.env, 41));
    assert_eq!(w.vault.request(&req).status, RequestStatus::Rejected);
    let f = w.vault.fund(&fund);
    assert_eq!((f.committed, f.available()), (0, 100 * USDC));
    assert!(w.vault.dispute(&d).upheld);
    assert_eq!(
        w.vault.try_resolve_dispute(&d, &false, &h(&w.env, 42)),
        Err(Ok(Error::DisputeAlreadyResolved))
    );
}

#[test]
fn dismissed_dispute_allows_immediate_release() {
    let w = world();
    let fund = w.funded_equipment();
    let req = w.approved_request(fund, 80 * USDC);
    let d = w.vault.open_dispute(&w.v1, &req, &h(&w.env, 40));
    w.vault.resolve_dispute(&d, &false, &h(&w.env, 41));
    assert_eq!(w.vault.request(&req).status, RequestStatus::Approved);
    // A dismissed dispute cannot be reopened to stall payment indefinitely.
    assert_eq!(
        w.vault.try_open_dispute(&w.sponsor_a, &req, &h(&w.env, 43)),
        Err(Ok(Error::DisputeWindowClosed))
    );
    w.vault.release(&req);
    assert_eq!(w.balance(&w.supplier), 80 * USDC);
}

#[test]
fn only_stakeholders_can_dispute_within_window() {
    let w = world();
    let fund = w.funded_equipment();
    let req = w.approved_request(fund, 10 * USDC);
    let stranger = Address::generate(&w.env);
    assert_eq!(
        w.vault.try_open_dispute(&stranger, &req, &h(&w.env, 1)),
        Err(Ok(Error::NotEligibleToDispute))
    );
    // sponsor_b funded nothing in this fund.
    assert_eq!(
        w.vault.try_open_dispute(&w.sponsor_b, &req, &h(&w.env, 1)),
        Err(Ok(Error::NotEligibleToDispute))
    );
    // Admin may dispute.
    w.vault.open_dispute(&w.admin, &req, &h(&w.env, 1));

    let req2 = w.approved_request(fund, 10 * USDC);
    w.advance(WINDOW);
    assert_eq!(
        w.vault.try_open_dispute(&w.sponsor_a, &req2, &h(&w.env, 1)),
        Err(Ok(Error::DisputeWindowClosed))
    );
}

#[test]
fn disputes_remain_available_while_paused() {
    let w = world();
    let fund = w.funded_equipment();
    let req = w.approved_request(fund, 10 * USDC);
    w.vault.set_paused(&true);
    w.vault.open_dispute(&w.sponsor_a, &req, &h(&w.env, 1));
}
