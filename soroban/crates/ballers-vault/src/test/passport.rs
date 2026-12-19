use super::*;
use crate::{Category, Error};

fn release_training(w: &World, fund: u64, amount: i128, sessions: u32) {
    let req = w.vault.submit_request(
        &w.academy,
        &fund,
        &w.coach_supplier,
        &amount,
        &sessions,
        &h(&w.env, 30),
    );
    w.vault
        .attach_invoice(&w.coach_supplier, &req, &h(&w.env, 31));
    w.vault.approve_request(&w.v1, &req);
    w.vault.approve_request(&w.v2, &req);
    w.advance(WINDOW);
    w.vault.release(&req);
}

#[test]
fn passport_records_verified_impact() {
    let w = world();
    // Player 1: boots.
    let boots = w.funded_equipment();
    let req = w.approved_request(boots, 80 * USDC);
    w.advance(WINDOW);
    w.vault.release(&req);

    // Player 2: training sessions and a trial journey.
    let training = w.fund(Category::Training, 200 * USDC);
    w.vault.contribute(&w.sponsor_a, &training, &(150 * USDC));
    release_training(&w, training, 60 * USDC, 12);
    let trial = w.fund(Category::Trial, 50 * USDC);
    w.vault.contribute(&w.sponsor_a, &trial, &(50 * USDC));
    let req = w.vault.submit_request(
        &w.academy,
        &trial,
        &w.coach_supplier,
        &(50 * USDC),
        &1,
        &h(&w.env, 1),
    );
    w.vault
        .attach_invoice(&w.coach_supplier, &req, &h(&w.env, 2));
    w.vault.approve_request(&w.v1, &req);
    w.vault.approve_request(&w.v2, &req);
    w.advance(WINDOW);
    w.vault.release(&req);

    assert_eq!(w.vault.sync_passport(&w.sponsor_a, &boots), 1);
    assert_eq!(w.vault.sync_passport(&w.sponsor_a, &training), 1);
    assert_eq!(w.vault.sync_passport(&w.sponsor_a, &trial), 1);
    // Idempotent.
    assert_eq!(w.vault.sync_passport(&w.sponsor_a, &training), 0);

    let p = w.vault.passport(&w.sponsor_a);
    assert_eq!(p.players_supported, 3);
    assert_eq!(p.funds_supported, 3);
    assert_eq!(p.equipment_purchases_verified, 1);
    assert_eq!(p.training_sessions_funded, 12);
    assert_eq!(p.trial_journeys_funded, 1);
    assert_eq!(p.total_contributed, 300 * USDC);
}

#[test]
fn late_sponsors_are_not_credited_for_earlier_purchases() {
    let w = world();
    let fund = w.fund(Category::Training, 200 * USDC);
    w.vault.contribute(&w.sponsor_a, &fund, &(100 * USDC));
    release_training(&w, fund, 50 * USDC, 10);
    w.vault.contribute(&w.sponsor_b, &fund, &(50 * USDC));
    release_training(&w, fund, 50 * USDC, 4);

    w.vault.sync_passport(&w.sponsor_a, &fund);
    w.vault.sync_passport(&w.sponsor_b, &fund);
    assert_eq!(w.vault.passport(&w.sponsor_a).training_sessions_funded, 14);
    assert_eq!(w.vault.passport(&w.sponsor_b).training_sessions_funded, 4);
}

#[test]
fn repeat_contributions_to_same_player_count_once() {
    let w = world();
    let player = w.verified_player();
    let f1 = w.vault.create_fund(
        &w.academy,
        &player,
        &Category::Equipment,
        &(10 * USDC),
        &h(&w.env, 1),
    );
    let f2 = w.vault.create_fund(
        &w.academy,
        &player,
        &Category::Training,
        &(10 * USDC),
        &h(&w.env, 1),
    );
    w.vault.contribute(&w.sponsor_a, &f1, &USDC);
    w.vault.contribute(&w.sponsor_a, &f1, &USDC);
    w.vault.contribute(&w.sponsor_a, &f2, &USDC);
    let p = w.vault.passport(&w.sponsor_a);
    assert_eq!((p.players_supported, p.funds_supported), (1, 2));
}

#[test]
fn non_sponsor_cannot_sync() {
    let w = world();
    let fund = w.funded_equipment();
    assert_eq!(
        w.vault.try_sync_passport(&w.sponsor_b, &fund),
        Err(Ok(Error::NotSponsor))
    );
}
