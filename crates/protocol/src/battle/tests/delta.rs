//! 컴팩트 델타: 픽스처 왕복, 바뀐 유닛만 담기, 프레임 대비 크기.

use living_world_domain::EntityId;
use serde_json::Value;

use crate::battle::*;

fn unit(id: u64, x: f64, hp: u32, state: UnitState) -> FrameUnit {
    FrameUnit {
        id: EntityId(id),
        pos: [x, 8.0],
        hp,
        mp: 10,
        cd: Vec::new(),
        state,
    }
}

fn frame(tick: u32, units: Vec<FrameUnit>) -> BattleFrame {
    BattleFrame {
        battle_id: BattleId(7),
        tick,
        units,
        events: Vec::new(),
        available_actions: Vec::new(),
    }
}

fn slots() -> UnitSlots {
    UnitSlots::new([EntityId(10), EntityId(11), EntityId(12)])
}

#[test]
fn delta_fixture_roundtrips() {
    let raw = include_str!("../../../fixtures/battle/battle_delta.json");
    let json: Value = serde_json::from_str(raw).unwrap();
    let message: BattleMessage = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(&message).unwrap(), json);
    let BattleMessage::BattleDelta(delta) = message else {
        panic!("battle_delta 이어야 한다");
    };
    assert_eq!(delta.units[0], DeltaUnit(0, 850, 800, 52, 10, 2));
}

#[test]
fn only_changed_units_are_sent() {
    let before = frame(
        1,
        vec![
            unit(10, 1.0, 50, UnitState::Idle),
            unit(11, 2.0, 50, UnitState::Idle),
            unit(12, 3.0, 50, UnitState::Idle),
        ],
    );
    let after = frame(
        2,
        vec![
            unit(10, 1.0, 50, UnitState::Idle),
            unit(11, 2.6, 50, UnitState::Moving),
            unit(12, 3.0, 40, UnitState::Idle),
        ],
    );
    let delta = BattleDelta::between(Some(&before), &after, &slots());
    assert_eq!(delta.tick, 2);
    assert_eq!(
        delta.units,
        vec![
            DeltaUnit(1, 260, 800, 50, 10, 1),
            DeltaUnit(2, 300, 800, 40, 10, 0)
        ]
    );
    assert!(delta.cd.is_empty());
}

#[test]
fn first_delta_carries_everyone_and_cooldown_changes_are_sparse() {
    let mut cooling = unit(11, 2.0, 50, UnitState::Idle);
    cooling.cd = vec![Cooldown {
        skill: "bite".into(),
        ticks: 3,
    }];
    let first = frame(1, vec![unit(10, 1.0, 50, UnitState::Idle), cooling.clone()]);
    let delta = BattleDelta::between(None, &first, &slots());
    assert_eq!(delta.units.len(), 2);
    assert_eq!(delta.cd, vec![DeltaCooldowns(1, cooling.cd.clone())]);

    let mut later = cooling;
    later.cd.clear();
    let next = frame(2, vec![unit(10, 1.0, 50, UnitState::Idle), later]);
    let delta = BattleDelta::between(Some(&first), &next, &slots());
    assert!(delta.units.is_empty());
    assert_eq!(delta.cd, vec![DeltaCooldowns(1, Vec::new())]);
}

#[test]
fn unknown_units_are_skipped_and_a_delta_is_smaller_than_the_frame() {
    let units: Vec<FrameUnit> = (0..200)
        .map(|i| unit(10 + i, f64::from(i as u32), 50, UnitState::Idle))
        .collect();
    let before = frame(1, units.clone());
    let mut moved = units;
    for u in moved.iter_mut().take(20) {
        u.pos[0] += 0.6;
        u.state = UnitState::Moving;
    }
    let after = frame(2, moved);
    let ids = (0..200).map(|i| EntityId(10 + i));
    let delta = BattleDelta::between(Some(&before), &after, &UnitSlots::new(ids));
    assert_eq!(delta.units.len(), 20);
    let full = serde_json::to_string(&BattleMessage::BattleFrame(after)).unwrap();
    let compact = serde_json::to_string(&BattleMessage::BattleDelta(delta)).unwrap();
    assert!(
        compact.len() * 10 < full.len(),
        "{} vs {}",
        compact.len(),
        full.len()
    );
    let none = BattleDelta::between(Some(&before), &before, &UnitSlots::default());
    assert!(none.units.is_empty());
}
