use super::*;
use crate::{Error, MilestoneKind, MilestoneStatus};

#[test]
fn academy_proposes_independent_verifier_confirms() {
    let w = world();
    let player = w.verified_player();
    let m = w.vault.propose_milestone(
        &w.academy,
        &player,
        &MilestoneKind::ProfessionalTrial,
        &h(&w.env, 50),
    );
    assert_eq!(w.vault.milestone(&m).status, MilestoneStatus::Pending);
    w.vault.decide_milestone(&w.v2, &m, &true, &None);
    let ms = w.vault.milestone(&m);
    assert_eq!(ms.status, MilestoneStatus::Verified);
    assert_eq!(ms.verifier, Some(w.v2.clone()));
    assert_eq!(
        w.vault.try_decide_milestone(&w.v1, &m, &false, &None),
        Err(Ok(Error::InvalidMilestoneState))
    );
}

#[test]
fn milestone_rejection_and_role_checks() {
    let w = world();
    let player = w.verified_player();
    let m = w.vault.propose_milestone(
        &w.academy,
        &player,
        &MilestoneKind::Tournament,
        &h(&w.env, 50),
    );
    assert_eq!(
        w.vault.try_decide_milestone(&w.academy, &m, &true, &None),
        Err(Ok(Error::WrongRole))
    );
    w.vault
        .decide_milestone(&w.v1, &m, &false, &Some(h(&w.env, 51)));
    assert_eq!(w.vault.milestone(&m).status, MilestoneStatus::Rejected);
}

#[test]
fn milestones_need_verified_player_of_same_academy() {
    let w = world();
    let unverified = w.vault.register_player(&w.academy, &h(&w.env, 10), &false);
    assert_eq!(
        w.vault.try_propose_milestone(
            &w.academy,
            &unverified,
            &MilestoneKind::TrainingBlock,
            &h(&w.env, 1)
        ),
        Err(Ok(Error::PlayerNotVerified))
    );
    let player = w.verified_player();
    assert_eq!(
        w.vault.try_propose_milestone(
            &w.other_academy,
            &player,
            &MilestoneKind::TrainingBlock,
            &h(&w.env, 1)
        ),
        Err(Ok(Error::NotFundAcademy))
    );
}
