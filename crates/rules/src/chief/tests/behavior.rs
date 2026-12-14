use living_world_domain::faction::Faction;

use super::*;
use crate::random::SeededRandom;

fn pick(all: &[Faction], name: &str, risk: u8, blocked: bool, seed: u64) -> ChiefDecision {
    decide(
        faction(all, name),
        &world(all, risk, blocked),
        &mut SeededRandom::new(seed),
    )
}

#[test]
fn hungry_orcs_scout_or_raid() {
    let all = factions();
    for seed in 0..50 {
        let decision = pick(&all, "redfang_orcs", 0, false, seed);
        assert!(
            matches!(
                decision.action,
                ChiefAction::Scout { .. } | ChiefAction::Attack { .. }
            ),
            "seed {seed}: {:?}",
            decision.action
        );
    }
}

#[test]
fn hunger_raises_the_raiders_appetite_for_attack_and_scouting() {
    let hungry = factions();
    let mut fed = factions();
    fed.iter_mut()
        .find(|faction| faction.id.0 == "redfang_orcs")
        .unwrap()
        .resources
        .food = 900;
    let target = id("arden_kingdom");
    for action in [
        ChiefAction::Attack {
            target: target.clone(),
        },
        ChiefAction::Scout { target },
    ] {
        let when_hungry = utility(
            faction(&hungry, "redfang_orcs"),
            &action,
            &world(&hungry, 0, false),
        );
        let when_fed = utility(
            faction(&fed, "redfang_orcs"),
            &action,
            &world(&fed, 0, false),
        );
        assert!(when_hungry > when_fed, "{action:?}");
    }
}

#[test]
fn kingdom_recruits_when_risk_is_high() {
    let all = factions();
    for seed in 0..50 {
        let decision = pick(&all, "arden_kingdom", 80, false, seed);
        assert_eq!(
            decision.action,
            ChiefAction::Supply {
                kind: SupplyKind::Troops
            }
        );
        assert_eq!(decision.effect.troops_gain, SUPPLY_TROOPS_GAIN);
    }
    let calm = pick(&all, "arden_kingdom", 10, false, 1);
    assert_ne!(
        calm.action,
        ChiefAction::Supply {
            kind: SupplyKind::Troops
        }
    );
}

#[test]
fn merchants_ask_for_supply_when_trade_is_blocked() {
    let all = factions();
    for seed in 0..50 {
        let decision = pick(&all, "merchant_league", 0, true, seed);
        assert_eq!(
            decision.action,
            ChiefAction::Supply {
                kind: SupplyKind::Food
            }
        );
    }
}

#[test]
fn same_seed_and_state_give_the_same_decision() {
    let all = factions();
    for name in ["redfang_orcs", "arden_kingdom", "merchant_league"] {
        assert_eq!(
            pick(&all, name, 30, false, 7),
            pick(&all, name, 30, false, 7)
        );
    }
}

#[test]
fn a_broke_faction_can_only_wait_or_do_free_things() {
    let mut all = factions();
    for faction in &mut all {
        faction.resources.food = 0;
        faction.resources.troops = 0;
    }
    let me = faction(&all, "arden_kingdom");
    let allowed = allowed_actions(me, &world(&all, 90, false));
    assert_eq!(
        allowed
            .iter()
            .map(|(action, _)| action.clone())
            .collect::<Vec<_>>(),
        [ChiefAction::Wait]
    );
    let decision = decide(me, &world(&all, 90, false), &mut SeededRandom::new(1));
    assert_eq!(decision.action, ChiefAction::Wait);
}

#[test]
fn chosen_action_always_passes_validation() {
    let all = factions();
    for name in ["redfang_orcs", "arden_kingdom", "merchant_league"] {
        for seed in 0..20 {
            let decision = pick(&all, name, 70, seed % 2 == 0, seed);
            let checked = validate(
                faction(&all, name),
                &decision.action,
                &world(&all, 70, seed % 2 == 0),
            );
            assert_eq!(checked, Ok(decision.effect));
        }
    }
}
