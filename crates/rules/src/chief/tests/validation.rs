use living_world_domain::faction::Diplomacy;

use super::*;

#[test]
fn shortage_is_refused_with_the_reason() {
    let mut all = factions();
    all.iter_mut()
        .find(|faction| faction.id.0 == "redfang_orcs")
        .unwrap()
        .resources
        .food = 10;
    let orcs = faction(&all, "redfang_orcs");
    let w = world(&all, 0, false);
    assert_eq!(
        validate(
            orcs,
            &ChiefAction::Scout {
                target: id("arden_kingdom")
            },
            &w
        ),
        Err(ChiefError::NotEnoughFood {
            need: SCOUT_FOOD_COST,
            have: 10
        })
    );
}

#[test]
fn attack_needs_troops_and_a_non_peaceful_target() {
    let all = factions();
    let w = world(&all, 0, false);
    let merchants = faction(&all, "merchant_league");
    // 상인 연합은 병력 120 < 200 이고 왕국과는 평화다.
    assert_eq!(
        validate(
            merchants,
            &ChiefAction::Attack {
                target: id("arden_kingdom")
            },
            &w
        ),
        Err(ChiefError::WrongDiplomacy)
    );
    assert!(matches!(
        validate(
            merchants,
            &ChiefAction::Attack {
                target: id("redfang_orcs")
            },
            &w
        ),
        Err(ChiefError::NotEnoughTroops { .. })
    ));
    let orcs = faction(&all, "redfang_orcs");
    let effect = validate(
        orcs,
        &ChiefAction::Attack {
            target: id("arden_kingdom"),
        },
        &w,
    )
    .unwrap();
    assert_eq!(effect.food_cost, ATTACK_FOOD_COST);
    assert_eq!(effect.diplomacy.unwrap().to, Diplomacy::War);
}

#[test]
fn targets_must_exist_and_not_be_oneself() {
    let all = factions();
    let w = world(&all, 0, false);
    let kingdom = faction(&all, "arden_kingdom");
    assert_eq!(
        validate(
            kingdom,
            &ChiefAction::Scout {
                target: id("arden_kingdom")
            },
            &w
        ),
        Err(ChiefError::SelfTarget)
    );
    assert_eq!(
        validate(
            kingdom,
            &ChiefAction::Scout {
                target: id("nobody")
            },
            &w
        ),
        Err(ChiefError::UnknownTarget("nobody".to_owned()))
    );
}

#[test]
fn recruitment_is_clipped_to_the_cap_and_refused_at_it() {
    let mut all = factions();
    let w_all = all.clone();
    let kingdom = all.iter_mut().find(|f| f.id.0 == "arden_kingdom").unwrap();
    kingdom.resources.troops = kingdom.troops_cap - 10;
    let w = world(&w_all, 0, false);
    let effect = validate(
        kingdom,
        &ChiefAction::Supply {
            kind: SupplyKind::Troops,
        },
        &w,
    )
    .unwrap();
    assert_eq!(effect.troops_gain, 10);
    kingdom.resources.troops = kingdom.troops_cap;
    assert_eq!(
        validate(
            kingdom,
            &ChiefAction::Supply {
                kind: SupplyKind::Troops
            },
            &w
        ),
        Err(ChiefError::TroopsAtCap)
    );
}

#[test]
fn negotiation_eases_the_relation_one_step() {
    let mut all = factions();
    // 배가 찬 약탈 세력만 협상을 받는다 (굶주리면 거절).
    all.iter_mut()
        .find(|f| f.id.0 == "redfang_orcs")
        .unwrap()
        .resources
        .food = 1_000;
    let w = world(&all, 0, false);
    let kingdom = faction(&all, "arden_kingdom");
    let effect = validate(
        kingdom,
        &ChiefAction::Negotiate {
            target: id("redfang_orcs"),
        },
        &w,
    )
    .unwrap();
    assert_eq!(effect.diplomacy.unwrap().to, Diplomacy::Peace);
    assert_eq!(
        validate(
            kingdom,
            &ChiefAction::Negotiate {
                target: id("merchant_league")
            },
            &w
        ),
        Err(ChiefError::WrongDiplomacy)
    );
}

#[test]
fn actions_round_trip_as_json_for_ai_proposals() {
    let action = ChiefAction::Supply {
        kind: SupplyKind::Food,
    };
    let json = serde_json::to_string(&action).unwrap();
    assert_eq!(json, r#"{"action":"supply","kind":"food"}"#);
    assert_eq!(serde_json::from_str::<ChiefAction>(&json).unwrap(), action);
}

#[test]
fn a_hungry_raider_refuses_to_negotiate() {
    let all = factions();
    let w = world(&all, 0, false);
    let orcs = faction(&all, "redfang_orcs");
    assert!(orcs.resources.food < orcs.resources.troops);
    assert_eq!(
        validate(
            faction(&all, "arden_kingdom"),
            &ChiefAction::Negotiate {
                target: id("redfang_orcs")
            },
            &w
        ),
        Err(ChiefError::Refused)
    );
}
