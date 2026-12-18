use soroban_sdk::testutils::Address as _;
use soroban_sdk::Address;

use super::*;
use crate::{Category, Error, FundStatus};

#[test]
fn minor_needs_guardian_consent_before_fundraising() {
    let w = world();
    let player = w.vault.register_player(&w.academy, &h(&w.env, 10), &true);
    // Unverified players cannot raise money at all.
    assert_eq!(
        w.vault.try_create_fund(
            &w.academy,
            &player,
            &Category::Equipment,
            &USDC,
            &h(&w.env, 1)
        ),
        Err(Ok(Error::PlayerNotVerified))
    );
    assert_eq!(
        w.vault.try_verify_player(&w.v1, &player, &None),
        Err(Ok(Error::ConsentRequired))
    );
    w.vault.verify_player(&w.v1, &player, &Some(h(&w.env, 77)));
    let p = w.vault.player(&player);
    assert_eq!(p.consent_hash, Some(h(&w.env, 77)));
    w.vault.create_fund(
        &w.academy,
        &player,
        &Category::Equipment,
        &USDC,
        &h(&w.env, 1),
    );
}

#[test]
fn academy_cannot_verify_its_own_player() {
    let w = world();
    let player = w.vault.register_player(&w.academy, &h(&w.env, 10), &false);
    assert_eq!(
        w.vault.try_verify_player(&w.academy, &player, &None),
        Err(Ok(Error::WrongRole))
    );
}

#[test]
fn profile_change_voids_verification() {
    let w = world();
    let player = w.verified_player();
    w.vault
        .update_player_profile(&w.academy, &player, &h(&w.env, 12), &false);
    assert!(w.vault.player(&player).verified_by.is_none());
    assert_eq!(
        w.vault.try_create_fund(
            &w.academy,
            &player,
            &Category::Equipment,
            &USDC,
            &h(&w.env, 1)
        ),
        Err(Ok(Error::PlayerNotVerified))
    );
}

#[test]
fn only_the_players_academy_creates_funds() {
    let w = world();
    let player = w.verified_player();
    assert_eq!(
        w.vault.try_create_fund(
            &w.other_academy,
            &player,
            &Category::Equipment,
            &USDC,
            &h(&w.env, 1)
        ),
        Err(Ok(Error::NotFundAcademy))
    );
}

#[test]
fn contributions_are_escrowed_and_capped_at_target() {
    let w = world();
    let fund = w.fund(Category::Equipment, 100 * USDC);
    w.vault.contribute(&w.sponsor_a, &fund, &(60 * USDC));
    w.vault.contribute(&w.sponsor_b, &fund, &(40 * USDC));
    assert_eq!(w.balance(&w.vault.address), 100 * USDC);
    assert_eq!(
        w.vault.try_contribute(&w.sponsor_a, &fund, &1),
        Err(Ok(Error::FundTargetExceeded))
    );
    assert_eq!(
        w.vault.try_contribute(&w.sponsor_a, &fund, &0),
        Err(Ok(Error::InvalidAmount))
    );
    let f = w.vault.fund(&fund);
    assert_eq!((f.raised, f.sponsor_count), (100 * USDC, 2));
    assert_eq!(w.vault.contribution(&fund, &w.sponsor_a), 60 * USDC);
}

#[test]
fn contribution_requires_sponsor_auth() {
    let w = world();
    let fund = w.fund(Category::Equipment, 100 * USDC);
    w.vault.contribute(&w.sponsor_a, &fund, &USDC);
    let auths = w.env.auths();
    assert_eq!(auths[0].0, w.sponsor_a);
}

#[test]
fn closed_fund_rejects_contributions_but_stays_spendable() {
    let w = world();
    let fund = w.fund(Category::Equipment, 100 * USDC);
    w.vault.contribute(&w.sponsor_a, &fund, &(50 * USDC));
    w.vault.close_fund(&w.academy, &fund);
    assert_eq!(
        w.vault.try_contribute(&w.sponsor_a, &fund, &USDC),
        Err(Ok(Error::FundNotOpen))
    );
    let req = w.approved_request(fund, 50 * USDC);
    w.advance(WINDOW);
    w.vault.release(&req);
    assert_eq!(w.balance(&w.supplier), 50 * USDC);
}

#[test]
fn cancelled_fund_refunds_sponsors_pro_rata_exactly() {
    let w = world();
    let fund = w.fund(Category::Equipment, 100 * USDC);
    w.vault.contribute(&w.sponsor_a, &fund, &(2 * USDC + 1));
    w.vault.contribute(&w.sponsor_b, &fund, &(USDC));
    // Spend part of it first.
    let req = w.approved_request(fund, USDC);
    w.advance(WINDOW);
    w.vault.release(&req);

    let stranger = Address::generate(&w.env);
    assert_eq!(
        w.vault.try_cancel_fund(&stranger, &fund),
        Err(Ok(Error::Unauthorized))
    );
    w.vault.cancel_fund(&w.academy, &fund);
    assert_eq!(w.vault.fund(&fund).status, FundStatus::Cancelled);

    let a_before = w.balance(&w.sponsor_a);
    let b_before = w.balance(&w.sponsor_b);
    let a = w.vault.claim_refund(&w.sponsor_a, &fund);
    let b = w.vault.claim_refund(&w.sponsor_b, &fund);
    assert_eq!(a + b, 2 * USDC + 1);
    assert_eq!(w.balance(&w.sponsor_a) - a_before, a);
    assert_eq!(w.balance(&w.sponsor_b) - b_before, b);
    assert_eq!(w.balance(&w.vault.address), 0);
    assert_eq!(
        w.vault.try_claim_refund(&w.sponsor_a, &fund),
        Err(Ok(Error::AlreadyRefunded))
    );
    assert_eq!(
        w.vault.try_claim_refund(&stranger, &fund),
        Err(Ok(Error::NotSponsor))
    );
    assert_eq!(w.vault.passport(&w.sponsor_a).total_refunded, a);
}

#[test]
fn cannot_cancel_with_money_reserved() {
    let w = world();
    let fund = w.funded_equipment();
    w.invoiced_request(fund, 10 * USDC);
    assert_eq!(
        w.vault.try_cancel_fund(&w.academy, &fund),
        Err(Ok(Error::FundHasCommitments))
    );
    // Admin can cancel too, once nothing is reserved.
    let fund2 = w.funded_equipment();
    w.vault.cancel_fund(&w.admin, &fund2);
}

#[test]
fn refunds_only_after_cancellation() {
    let w = world();
    let fund = w.funded_equipment();
    assert_eq!(
        w.vault.try_claim_refund(&w.sponsor_a, &fund),
        Err(Ok(Error::FundNotCancelled))
    );
}
