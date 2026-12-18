use living_world_domain::EntityId;
use living_world_domain::unit::{Army, Unit, UnitKind, UnitStatus, UnitUpkeep};

use super::fixtures::unit;
use crate::army::*;
use crate::bond::BondEvent;

fn merc(id: u64, wage: u32, morale: u32) -> Unit {
    Unit {
        kind: UnitKind::Mercenary,
        upkeep: UnitUpkeep {
            morale: Some(morale),
            wage: Some(wage),
            hired_at: Some(0),
        },
        ..unit(id)
    }
}

fn wolf(id: u64, morale: u32, bond: u32) -> Unit {
    let mut wolf = unit(id);
    wolf.upkeep.morale = Some(morale);
    wolf.growth.bond = Some(bond);
    wolf
}

fn army(units: Vec<Unit>) -> Army {
    units.into_iter().fold(Army::empty(), |mut army, unit| {
        army.try_add(unit).unwrap();
        army
    })
}

fn settle(army: &Army, gold: u32, food: u32) -> UpkeepOutcome {
    settle_upkeep(UpkeepInput {
        army,
        gold,
        food,
        leadership: 0,
        led: 0.0,
        day: 0,
    })
}

#[test]
fn an_empty_army_does_nothing() {
    let out = settle(&Army::empty(), 0, 0);
    assert_eq!(
        (out.gold, out.food, out.wage_paid, out.food_used),
        (0, 0, 0, 0)
    );
    assert!(out.morale.is_empty() && out.bond.is_empty() && out.deserted.is_empty());
}

#[test]
fn paid_and_fed_units_gain_morale_and_pay_costs() {
    let army = army(vec![merc(1, 10, 70), wolf(2, 70, 20)]);
    let out = settle(&army, 100, 10);
    assert_eq!(
        (out.gold, out.food, out.wage_paid, out.food_used),
        (90, 7, 10, 3)
    );
    assert!(
        out.morale
            .iter()
            .all(|c| c.delta == 5 && c.cause == MoraleCause::Upkeep)
    );
    assert_eq!(out.bond, vec![(EntityId(2), BondEvent::Fed)]);
}

#[test]
fn leadership_adds_to_the_gain_and_morale_caps_at_100() {
    let army = army(vec![wolf(1, 97, 20)]);
    let out = settle_upkeep(UpkeepInput {
        army: &army,
        gold: 0,
        food: 5,
        leadership: 2,
        led: 0.0,
        day: 0,
    });
    assert_eq!(out.army.get(EntityId(1)).unwrap().upkeep.morale, Some(100));
    assert_eq!(out.morale[0].delta, 3);
}

#[test]
fn unpaid_mercenaries_lose_fifteen_from_the_first_that_cannot_be_paid() {
    let army = army(vec![merc(1, 10, 70), merc(2, 10, 70), merc(3, 5, 70)]);
    let out = settle(&army, 12, 10);
    assert_eq!(out.unpaid, vec![EntityId(2), EntityId(3)]);
    assert_eq!((out.wage_paid, out.gold), (10, 2));
    let by = |id| out.morale.iter().find(|c| c.unit == EntityId(id)).unwrap();
    assert_eq!((by(1).delta, by(2).delta, by(3).delta), (5, -15, -15));
}

#[test]
fn injured_mercenaries_cost_half_rounded_up() {
    let mut hurt = merc(1, 7, 70);
    hurt.status = UnitStatus::Injured;
    let army = army(vec![hurt]);
    assert_eq!(upkeep_need(&army).wage, 4);
    assert_eq!(settle(&army, 4, 1).unpaid, Vec::<EntityId>::new());
}

#[test]
fn starving_costs_ten_softened_by_bond_and_monsters_eat_two() {
    let army = army(vec![wolf(1, 70, 0), wolf(2, 70, 100), merc(3, 0, 70)]);
    assert_eq!(upkeep_need(&army).food, 5);
    let out = settle(&army, 0, 2);
    assert_eq!(out.starving, vec![EntityId(2), EntityId(3)]);
    let by = |id| out.morale.iter().find(|c| c.unit == EntityId(id)).unwrap();
    assert_eq!(by(1).delta, 5);
    // 유대감 100: 10 × 0.5 = 5. 용병은 보정 없이 10.
    assert_eq!((by(2).delta, by(3).delta), (-5, -10));
    assert!(out.bond.contains(&(EntityId(2), BondEvent::Starved)));
}

#[test]
fn unpaid_and_starved_add_up_and_zero_morale_deserts() {
    let army = army(vec![merc(1, 10, 25)]);
    let out = settle(&army, 0, 0);
    assert_eq!(out.morale[0].delta, -25);
    assert_eq!(out.morale[0].cause, MoraleCause::UnpaidAndStarved);
    assert_eq!(out.deserted.len(), 1);
    assert_eq!(out.army.used_slots(), 0);
    assert!(out.bond.is_empty());
}

#[test]
fn crossing_below_twenty_warns_once() {
    let army = army(vec![wolf(1, 25, 0), wolf(2, 15, 0)]);
    let out = settle(&army, 0, 0);
    assert_eq!(out.warned, vec![EntityId(1)]);
}

#[test]
fn settlement_is_deterministic() {
    let army = army(vec![merc(1, 10, 70), wolf(2, 40, 30)]);
    assert_eq!(settle(&army, 5, 1), settle(&army, 5, 1));
}

#[test]
fn morale_effect_bands_and_roster() {
    assert_eq!(
        [100, 70, 69, 40, 39, 20].map(morale_percent),
        [100, 100, 90, 90, 75, 75]
    );
    let mut u = unit(1);
    u.upkeep.morale = Some(19);
    assert!(!battle_ready(&u));
    u.upkeep.morale = Some(20);
    assert!(battle_ready(&u));
    u.status = UnitStatus::Injured;
    assert!(!battle_ready(&u));
}

#[test]
fn morale_scales_only_attack_defense_accuracy() {
    let base = unit(1).stats;
    let shaken = morale_stats(base, 50);
    assert_eq!(shaken.attack, base.attack * 9 / 10);
    assert_eq!((shaken.max_hp, shaken.evasion), (base.max_hp, base.evasion));
    assert_eq!(morale_stats(base, 90), base);
}

#[test]
fn battle_results_move_morale() {
    let mut a = wolf(1, 70, 0);
    assert_eq!(apply_battle_morale(&mut a, BattleMorale::Won, 0.0), 3);
    assert_eq!(apply_battle_morale(&mut a, BattleMorale::Lost, 0.0), -10);
    let mut loyal = wolf(2, 70, 100);
    assert_eq!(apply_battle_morale(&mut loyal, BattleMorale::Lost, 0.0), -5);
    let mut top = wolf(3, 99, 0);
    assert_eq!(apply_battle_morale(&mut top, BattleMorale::Won, 0.0), 1);
}

#[test]
fn leadership_raises_hired_recovery_and_softens_their_defeat_but_not_wolves() {
    let mut merc = merc(5, 0, 50);
    let army = army(vec![merc.clone(), wolf(1, 50, 0)]);
    let out = settle_upkeep(UpkeepInput {
        army: &army,
        gold: 100,
        food: 5,
        leadership: 0,
        led: 1.0,
        day: 0,
    });
    // 용병 +5 → +7 (×1.5 버림), 늑대는 그대로 +5.
    assert_eq!(out.army.get(EntityId(5)).unwrap().upkeep.morale, Some(57));
    assert_eq!(out.army.get(EntityId(1)).unwrap().upkeep.morale, Some(55));
    assert_eq!(apply_battle_morale(&mut merc, BattleMorale::Lost, 1.0), -7);
    let mut wolf = wolf(2, 70, 0);
    assert_eq!(apply_battle_morale(&mut wolf, BattleMorale::Lost, 1.0), -10);
}
