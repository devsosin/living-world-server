use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::unit::{Unit, UnitGrowth, UnitKind, UnitStatus};

use super::*;

fn unit(kind: UnitKind, bond: Option<u32>) -> Unit {
    Unit {
        id: EntityId(9),
        name: "u".into(),
        kind,
        stats: Attributes::ZERO,
        hp: 1,
        status: UnitStatus::Ready,
        growth: UnitGrowth {
            bond,
            ..UnitGrowth::default()
        },
        upkeep: Default::default(),
        sheet: Default::default(),
    }
}

fn wolf(bond: Option<u32>) -> Unit {
    unit(
        UnitKind::CapturedMonster {
            species: MonsterSpeciesId::new("wolf"),
        },
        bond,
    )
}

#[test]
fn deltas_match_the_design() {
    let table = [
        (BondEvent::BattleWon, 2),
        (BondEvent::Fed, 1),
        (BondEvent::FeedAction, 3),
        (BondEvent::Downed, -3),
        (BondEvent::Starved, -3),
    ];
    for (event, delta) in table {
        assert_eq!(bond_delta(event), delta);
        let mut tamed = wolf(Some(50));
        let change = apply_bond_event(&mut tamed, event).unwrap();
        assert_eq!((change.delta, change.bond), (delta, (50 + delta) as u32));
        assert_eq!(tamed.growth.bond, Some(change.bond));
    }
}

#[test]
fn bond_is_clamped_and_a_legacy_unit_starts_at_twenty() {
    let mut full = wolf(Some(99));
    let change = apply_bond_event(&mut full, BondEvent::FeedAction).unwrap();
    assert_eq!((change.delta, change.bond), (1, 100));
    let mut zero = wolf(Some(1));
    let change = apply_bond_event(&mut zero, BondEvent::Downed).unwrap();
    assert_eq!((change.delta, change.bond), (-1, 0));
    assert_eq!(
        apply_bond_event(&mut zero, BondEvent::Starved)
            .unwrap()
            .delta,
        0
    );
    let mut legacy = wolf(None);
    assert_eq!(
        apply_bond_event(&mut legacy, BondEvent::Fed).unwrap().bond,
        21
    );
}

#[test]
fn only_captured_monsters_have_bond() {
    let mut mercenary = unit(UnitKind::Mercenary, None);
    assert_eq!(apply_bond_event(&mut mercenary, BondEvent::BattleWon), None);
    assert_eq!(mercenary.growth.bond, None);
}

#[test]
fn morale_drop_shrinks_with_bond_rounds_and_keeps_at_least_one() {
    assert_eq!(soften_morale_drop(20, 0), 20);
    assert_eq!(soften_morale_drop(20, 50), 15);
    assert_eq!(soften_morale_drop(20, 100), 10);
    assert_eq!(soften_morale_drop(15, 100), 8); // 7.5 → 8
    assert_eq!(soften_morale_drop(1, 100), 1);
    assert_eq!(soften_morale_drop(0, 100), 0);
    assert_eq!(soften_morale_drop(10, 20), 9);
}

#[test]
fn the_leadership_boost_is_the_factor_on_average_and_never_touches_drops() {
    // 승리 +2 × 1.2 = 2.4: 소수부 0.4 는 roll 이 0.6 이상일 때만 올림이라 평균이 정확히 2.4 다.
    let gain = |roll: f64| {
        let mut tamed = wolf(Some(50));
        apply_bond_event_boosted(&mut tamed, BondEvent::BattleWon, 1.2, roll)
            .unwrap()
            .delta
    };
    assert_eq!(
        (gain(0.0), gain(0.59), gain(0.61), gain(0.99)),
        (2, 2, 3, 3)
    );
    let mean: f64 = (0..1000)
        .map(|i| f64::from(gain(f64::from(i) / 1000.0)))
        .sum::<f64>()
        / 1000.0;
    assert!((mean - 2.4).abs() < 0.01, "{mean}");
    let mut tamed = wolf(Some(50));
    let drop = apply_bond_event_boosted(&mut tamed, BondEvent::Downed, 1.2, 0.99).unwrap();
    assert_eq!(drop.delta, -3);
    // 배수 1 이면 옛 식과 같다.
    let mut plain = wolf(Some(50));
    assert_eq!(
        apply_bond_event_boosted(&mut plain, BondEvent::Fed, 1.0, 0.99)
            .unwrap()
            .delta,
        1
    );
    let mut mercenary = unit(UnitKind::Mercenary, None);
    assert_eq!(
        apply_bond_event_boosted(&mut mercenary, BondEvent::BattleWon, 1.2, 0.9),
        None
    );
}
