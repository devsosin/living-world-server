use living_world_domain::character::Character;
use living_world_domain::ids::{FactionId, RegionId};
use living_world_domain::world::static_world;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::*;
use crate::action::{ActionId, ActionRequest, ActionResponse};
use crate::error::ErrorCode;
use crate::event::{EventBody, EventKind, WorldEvent};
use crate::path::MoveMode;

fn roundtrip<T: Serialize + DeserializeOwned>(raw: &str) -> T {
    let json: Value = serde_json::from_str(raw).unwrap();
    let parsed: T = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(&parsed).unwrap(), json);
    parsed
}

fn event(raw: &str) -> WorldEvent {
    roundtrip(raw)
}

#[test]
fn world_view_roundtrips() {
    let view: WorldView = roundtrip(include_str!("../../fixtures/world/world_view.json"));
    assert_eq!(view.factions.len(), 3);
    assert_eq!(view.events[0].state, WorldEventState::Active);
    assert_eq!(
        view.events[0].my_contribution,
        Some(ContributionView { amount: 10 })
    );
    assert_eq!(view.events[1].my_contribution, None);
}

#[test]
fn fixture_factions_and_territories_match_the_static_world() {
    let world = static_world().unwrap();
    let view: WorldView = roundtrip(include_str!("../../fixtures/world/world_view.json"));
    let factions: Vec<FactionView> = world.factions.iter().map(FactionView::from).collect();
    assert_eq!(view.factions, factions);
    for fixture in &view.territories {
        let domain = world
            .territories
            .iter()
            .find(|t| t.region == fixture.region_id)
            .unwrap();
        assert_eq!(&TerritoryView::from(domain), fixture);
    }
}

#[test]
fn event_fixtures_roundtrip_with_their_kinds() {
    let cases = [
        (
            include_str!("../../fixtures/world/event_world_event_started.json"),
            EventKind::WorldEventStarted,
        ),
        (
            include_str!("../../fixtures/world/event_world_event_updated.json"),
            EventKind::WorldEventUpdated,
        ),
        (
            include_str!("../../fixtures/world/event_world_event_resolved.json"),
            EventKind::WorldEventResolved,
        ),
        (
            include_str!("../../fixtures/world/event_territory_changed.json"),
            EventKind::TerritoryChanged,
        ),
        (
            include_str!("../../fixtures/world/event_chief_action.json"),
            EventKind::ChiefAction,
        ),
        (
            include_str!("../../fixtures/world/event_war_report_ongoing.json"),
            EventKind::WarReport,
        ),
        (
            include_str!("../../fixtures/world/event_war_report_ended.json"),
            EventKind::WarReport,
        ),
    ];
    for (raw, kind) in cases {
        assert_eq!(event(raw).body.kind(), kind);
    }
}

#[test]
fn resolved_event_carries_summary_and_outcome() {
    let parsed = event(include_str!(
        "../../fixtures/world/event_world_event_resolved.json"
    ));
    let EventBody::WorldEventResolved { event, outcome } = parsed.body else {
        panic!("world_event_resolved 여야 한다");
    };
    assert_eq!(outcome, WorldEventOutcome::Success);
    assert_eq!(event.state, WorldEventState::Resolved);
}

#[test]
fn territory_changed_names_region_sides_and_cause() {
    let parsed = event(include_str!(
        "../../fixtures/world/event_territory_changed.json"
    ));
    let EventBody::TerritoryChanged {
        region_id,
        from,
        to,
        cause,
    } = parsed.body
    else {
        panic!("territory_changed 여야 한다");
    };
    assert_eq!(region_id, RegionId::new("gray_borderlands"));
    assert_eq!(
        (from, to),
        (
            FactionId::new("redfang_orcs"),
            FactionId::new("arden_kingdom")
        )
    );
    assert_eq!(cause, Some(WorldEventId("evt_3".into())));
}

#[test]
fn chief_action_names_faction_action_and_optional_region() {
    let parsed = event(include_str!("../../fixtures/world/event_chief_action.json"));
    let EventBody::ChiefAction {
        faction,
        action,
        region,
    } = parsed.body
    else {
        panic!("chief_action 여야 한다");
    };
    assert_eq!(faction, FactionId::new("redfang_orcs"));
    assert_eq!(action, ChiefActionKind::Scout);
    assert_eq!(region, Some(RegionId::new("north_woods")));
    // 지역이 없으면 필드가 생략된다.
    let json = serde_json::to_value(EventBody::ChiefAction {
        faction,
        action: ChiefActionKind::Supply,
        region: None,
    })
    .unwrap();
    assert_eq!(json["kind"], "chief_action");
    assert!(json["payload"].get("region").is_none());
}

#[test]
fn war_report_front_is_the_attackers_share_zero_to_one() {
    let ended = event(include_str!(
        "../../fixtures/world/event_war_report_ended.json"
    ));
    let EventBody::WarReport { front, sides, .. } = ended.body else {
        panic!("war_report 여야 한다");
    };
    // 점령으로 끝나면 공격측(sides[0])이 전선을 전부 차지한다.
    assert!((front - 1.0).abs() < f64::EPSILON);
    assert_eq!(sides[0].faction, FactionId::new("redfang_orcs"));
    assert!(sides.iter().all(|side| side.morale <= 100));
}

#[test]
fn war_report_outcome_only_when_ended() {
    let ongoing = event(include_str!(
        "../../fixtures/world/event_war_report_ongoing.json"
    ));
    let ended = event(include_str!(
        "../../fixtures/world/event_war_report_ended.json"
    ));
    let EventBody::WarReport {
        status,
        outcome,
        front,
        ..
    } = ongoing.body
    else {
        panic!("war_report 여야 한다");
    };
    assert_eq!((status, outcome), (WarStatus::Ongoing, None));
    assert!((0.0..=1.0).contains(&front));
    let EventBody::WarReport {
        status,
        outcome,
        sides,
        ..
    } = ended.body
    else {
        panic!("war_report 여야 한다");
    };
    assert_eq!(
        (status, outcome),
        (WarStatus::Ended, Some(WarOutcome::Occupied))
    );
    assert_eq!(sides.len(), 2);
}

#[test]
fn contribute_event_request_and_rejection_roundtrip() {
    let request: ActionRequest = roundtrip(include_str!(
        "../../fixtures/world/action_contribute_event.json"
    ));
    assert_eq!(request.action_id, ActionId::ContributeEvent);
    assert_eq!(request.target_id.as_deref(), Some("evt_1"));
    assert_eq!(
        (request.kind, request.amount),
        (Some(ContributionKind::Supply), Some(10))
    );
    let rejected: ActionResponse = roundtrip(include_str!(
        "../../fixtures/world/action_rejected_event_not_active.json"
    ));
    assert!(matches!(rejected, ActionResponse::Rejected(e)
        if e.code == ErrorCode::EventNotActive && e.http_status() == 422));
}

#[test]
fn scout_contribution_needs_no_amount() {
    let request: ActionRequest = roundtrip(include_str!(
        "../../fixtures/world/action_contribute_event_scout.json"
    ));
    assert_eq!(request.kind, Some(ContributionKind::Scout));
    assert_eq!(request.amount, None);
}

#[test]
fn run_mode_and_stamina_are_accepted_but_optional() {
    let request: ActionRequest = roundtrip(include_str!(
        "../../fixtures/world/action_move_to_point_run.json"
    ));
    assert_eq!(request.mode, Some(MoveMode::Run));
    let hero: Character = roundtrip(include_str!("../../fixtures/world/character_stamina.json"));
    assert_eq!(hero.stamina.map(|s| (s.current, s.max)), Some((80, 100)));
    let mut plain = serde_json::to_value(&hero).unwrap();
    plain.as_object_mut().unwrap().remove("stamina");
    let parsed: Character = serde_json::from_value(plain).unwrap();
    assert!(parsed.stamina.is_none());
    assert!(!serde_json::to_string(&parsed).unwrap().contains("stamina"));
}
