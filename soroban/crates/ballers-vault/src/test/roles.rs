use soroban_sdk::{testutils::Address as _, Address, Env};

use super::*;
use crate::{Error, Role};

#[test]
fn constructor_rejects_invalid_config() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let token = Address::generate(&env);
    // threshold 0 would let a request pass with only the academy's own say-so.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        env.register(BallersVault, (admin.clone(), token.clone(), 0u32, WINDOW));
    }));
    assert!(result.is_err());
}

#[test]
fn one_address_one_role() {
    let w = world();
    assert_eq!(
        w.vault
            .try_set_role(&w.academy, &Role::Verifier, &0, &h(&w.env, 9)),
        Err(Ok(Error::RoleConflict))
    );
    // Switching is possible only after deactivation.
    w.vault.deactivate_role(&w.academy);
    w.vault
        .set_role(&w.academy, &Role::Verifier, &0, &h(&w.env, 9));
    assert_eq!(w.vault.role(&w.academy).unwrap().role, Role::Verifier);
}

#[test]
fn admin_cannot_hold_a_role() {
    let w = world();
    assert_eq!(
        w.vault
            .try_set_role(&w.admin, &Role::Verifier, &0, &h(&w.env, 9)),
        Err(Ok(Error::AdminCannotHoldRole))
    );
}

#[test]
fn supplier_categories_are_validated() {
    let w = world();
    let s = Address::generate(&w.env);
    assert_eq!(
        w.vault.try_set_role(&s, &Role::Supplier, &0, &h(&w.env, 9)),
        Err(Ok(Error::InvalidConfig))
    );
    assert_eq!(
        w.vault
            .try_set_role(&s, &Role::Supplier, &(1 << 6), &h(&w.env, 9)),
        Err(Ok(Error::InvalidConfig))
    );
    assert_eq!(
        w.vault.try_set_role(&s, &Role::Academy, &1, &h(&w.env, 9)),
        Err(Ok(Error::InvalidConfig))
    );
}

#[test]
fn config_bounds() {
    let w = world();
    assert_eq!(
        w.vault.try_set_config(&0, &WINDOW),
        Err(Ok(Error::InvalidConfig))
    );
    assert_eq!(
        w.vault.try_set_config(&11, &WINDOW),
        Err(Ok(Error::InvalidConfig))
    );
    assert_eq!(
        w.vault.try_set_config(&2, &(31 * 24 * 3600)),
        Err(Ok(Error::InvalidConfig))
    );
    w.vault.set_config(&3, &3600);
    let c = w.vault.config();
    assert_eq!((c.verifier_threshold, c.dispute_window_secs), (3, 3600));
}

#[test]
fn two_step_admin_handover() {
    let w = world();
    let next = Address::generate(&w.env);
    assert_eq!(w.vault.try_accept_admin(), Err(Ok(Error::NoPendingAdmin)));
    w.vault.propose_admin(&next);
    assert_eq!(w.vault.admin(), w.admin);
    w.vault.accept_admin();
    assert_eq!(w.vault.admin(), next);
}

#[test]
fn role_holder_cannot_become_admin() {
    let w = world();
    assert_eq!(
        w.vault.try_propose_admin(&w.v1),
        Err(Ok(Error::AdminCannotHoldRole))
    );
}

#[test]
fn admin_actions_require_admin_auth() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let token = Address::generate(&env);
    let id = env.register(BallersVault, (admin.clone(), token, 2u32, WINDOW));
    let vault = BallersVaultClient::new(&env, &id);
    // No auth mocked: the admin signature is missing, so the call must fail.
    assert!(vault.try_set_paused(&true).is_err());
    assert!(!vault.paused());
}

#[test]
fn pause_blocks_money_movement_but_not_safeguards() {
    let w = world();
    let fund = w.funded_equipment();
    let req = w.approved_request(fund, 80 * USDC);
    w.vault.set_paused(&true);
    assert_eq!(
        w.vault.try_contribute(&w.sponsor_b, &fund, &USDC),
        Err(Ok(Error::Paused))
    );
    w.advance(WINDOW);
    assert_eq!(w.vault.try_release(&req), Err(Ok(Error::Paused)));
    w.vault.set_paused(&false);
    w.vault.release(&req);
}
