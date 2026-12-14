use living_world_domain::event::{ContributionKind, EventOutcome, EventState, template};
use living_world_domain::time::GameTime;

use super::*;
use crate::war::WarOutcome;

#[test]
fn war_outcome_maps_to_event_outcome_and_closes_once() {
    let t = template("orc_border_conflict").unwrap();
    for (result, outcome, state) in [
        (
            WarOutcome::DefenseHeld,
            EventOutcome::Success,
            EventState::Resolved,
        ),
        (
            WarOutcome::Occupied,
            EventOutcome::Failure,
            EventState::Resolved,
        ),
        (
            WarOutcome::Truce,
            EventOutcome::Expired,
            EventState::Expired,
        ),
    ] {
        let mut e = event(t.id, 0);
        let closing = close_by_war(&mut e, result, GameTime(HOUR)).unwrap();
        assert_eq!(
            (closing.outcome, closing.conflict, e.state),
            (outcome, Some(result), state)
        );
        assert_eq!(e.closed_at, Some(GameTime(HOUR)));
        assert!(close_by_war(&mut e, result, GameTime(2 * HOUR)).is_err());
    }
}

#[test]
fn an_unfinished_war_ends_in_a_truce_at_the_deadline() {
    let t = template("orc_border_conflict").unwrap();
    let mut e = event(t.id, 0);
    let deadline = t.duration_hours * HOUR;
    assert_eq!(settle(&mut e, t, GameTime(deadline - 1)).unwrap(), None);
    let closing = settle(&mut e, t, GameTime(deadline)).unwrap().unwrap();
    assert_eq!(
        (closing.outcome, closing.conflict),
        (EventOutcome::Expired, Some(WarOutcome::Truce))
    );
}

#[test]
fn proposed_activates_once_and_cancels_only_while_open() {
    let t = template("scout_patrol").unwrap();
    let mut e = open(
        t,
        EventId::new("e"),
        RegionId::new("gray_borderlands"),
        vec![],
        GameTime(0),
        None,
        0,
    );
    assert_eq!(e.state, EventState::Proposed);
    assert_eq!(e.deadline, GameTime(24 * HOUR));
    activate(&mut e).unwrap();
    assert_eq!(
        activate(&mut e),
        Err(EventError::InvalidTransition(EventState::Active))
    );
    cancel(&mut e, GameTime(10)).unwrap();
    assert_eq!(e.state, EventState::Cancelled);
    assert!(cancel(&mut e, GameTime(11)).is_err());
    assert_eq!(e.closed_at, Some(GameTime(10)));
}

#[test]
fn reaching_the_goal_resolves_exactly_once() {
    let t = template("scout_patrol").unwrap();
    let mut e = event("scout_patrol", 0);
    contribute(&mut e, t, WHO, ContributionKind::Scout, 2, GameTime(60)).unwrap();
    let closing = settle(&mut e, t, GameTime(60)).unwrap().unwrap();
    assert_eq!(closing.outcome, EventOutcome::Success);
    assert_eq!(e.state, EventState::Resolved);
    // 한 번만 종결: 다시 정산하거나 기여할 수 없다.
    assert_eq!(
        settle(&mut e, t, GameTime(70)),
        Err(EventError::NotActive(EventState::Resolved))
    );
    assert_eq!(
        contribute(&mut e, t, WHO, ContributionKind::Scout, 1, GameTime(70)),
        Err(EventError::NotActive(EventState::Resolved))
    );
}

#[test]
fn deadline_expires_or_fails_by_template() {
    let t = template("scout_patrol").unwrap();
    let mut e = event("scout_patrol", 0);
    assert_eq!(settle(&mut e, t, GameTime(24 * HOUR - 1)).unwrap(), None);
    let closing = settle(&mut e, t, GameTime(24 * HOUR)).unwrap().unwrap();
    assert_eq!(
        (closing.outcome, e.state),
        (EventOutcome::Expired, EventState::Expired)
    );

    let t = template("orc_guard_attack").unwrap();
    let mut e = event("orc_guard_attack", 0);
    let closing = settle(&mut e, t, GameTime(24 * HOUR)).unwrap().unwrap();
    assert_eq!(
        (closing.outcome, e.state),
        (EventOutcome::Failure, EventState::Resolved)
    );
}

#[test]
fn contribution_is_validated_and_weighted() {
    let t = template("orc_scout_party").unwrap();
    let mut e = event("orc_scout_party", 0);
    // 이 사건은 보급을 받지 않는다.
    assert_eq!(
        contribute(&mut e, t, WHO, ContributionKind::Supply, 5, GameTime(1)),
        Err(EventError::NotAccepted(ContributionKind::Supply))
    );
    assert_eq!(
        contribute(&mut e, t, WHO, ContributionKind::Hunt, 0, GameTime(1)),
        Err(EventError::ZeroAmount)
    );
    let c = contribute(&mut e, t, WHO, ContributionKind::Hunt, 1, GameTime(1)).unwrap();
    assert_eq!((c.points, e.progress), (80, 80));
    assert_eq!(
        contribute(
            &mut e,
            t,
            WHO,
            ContributionKind::Hunt,
            1,
            GameTime(24 * HOUR)
        ),
        Err(EventError::PastDeadline)
    );
    assert_eq!(e.contributed_by(WHO), 1);
}

#[test]
fn proposed_event_cannot_take_contributions() {
    let t = template("scout_patrol").unwrap();
    let mut e = open(
        t,
        EventId::new("e"),
        RegionId::new("gray_borderlands"),
        vec![],
        GameTime(0),
        None,
        0,
    );
    assert_eq!(
        contribute(&mut e, t, WHO, ContributionKind::Scout, 1, GameTime(1)),
        Err(EventError::NotActive(EventState::Proposed))
    );
}
