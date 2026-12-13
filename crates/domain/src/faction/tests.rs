use super::*;
use crate::ids::FactionId;

fn orcs() -> Faction {
    Faction {
        id: FactionId::new("redfang_orcs"),
        name: "붉은엄니 부족".to_string(),
        resources: FactionResources {
            food: 100,
            troops: 90,
        },
        troops_cap: 100,
        diplomacy: vec![DiplomacyEntry {
            with: FactionId::new("arden_kingdom"),
            state: Diplomacy::Tension,
        }],
    }
}

#[test]
fn spending_more_food_than_held_fails_and_changes_nothing() {
    let mut res = orcs().resources;
    assert_eq!(
        res.spend_food(101),
        Err(FactionError::NotEnoughFood {
            need: 101,
            have: 100
        })
    );
    assert_eq!(res.food, 100);
    res.spend_food(40).unwrap();
    assert_eq!(res.food, 60);
}

#[test]
fn food_stops_at_the_cap() {
    let mut res = orcs().resources;
    res.add_food(u32::MAX);
    assert_eq!(res.food, FACTION_FOOD_MAX);
}

#[test]
fn losing_more_troops_than_held_fails() {
    let mut res = orcs().resources;
    assert!(res.lose_troops(91).is_err());
    res.lose_troops(90).unwrap();
    assert_eq!(res.troops, 0);
}

#[test]
fn recruiting_stops_at_the_troop_cap() {
    let mut faction = orcs();
    assert_eq!(faction.recruit(50), 10);
    assert_eq!(faction.resources.troops, 100);
    assert_eq!(faction.recruit(5), 0);
    assert!(faction.check().is_ok());
}

#[test]
fn troops_over_the_cap_fail_the_check() {
    let mut faction = orcs();
    faction.resources.troops = 101;
    assert_eq!(
        faction.check(),
        Err(FactionError::TroopsOverCap {
            troops: 101,
            cap: 100
        })
    );
}

#[test]
fn diplomacy_is_looked_up_by_the_other_faction() {
    let faction = orcs();
    assert_eq!(
        faction.diplomacy_with(&FactionId::new("arden_kingdom")),
        Some(Diplomacy::Tension)
    );
    assert_eq!(faction.diplomacy_with(&FactionId::new("nobody")), None);
}

#[test]
fn serde_roundtrip_and_default_cap() {
    let json = serde_json::to_string(&orcs()).unwrap();
    assert!(json.contains(r#""state":"tension""#));
    assert_eq!(serde_json::from_str::<Faction>(&json).unwrap(), orcs());
    let no_cap: Faction =
        serde_json::from_str(r#"{"id":"x","name":"x","resources":{"food":1,"troops":1}}"#).unwrap();
    assert_eq!(no_cap.troops_cap, DEFAULT_TROOPS_CAP);
    assert!(no_cap.diplomacy.is_empty());
}

#[test]
fn negative_resources_do_not_parse() {
    let bad = r#"{"id":"x","name":"x","resources":{"food":-1,"troops":1}}"#;
    assert!(serde_json::from_str::<Faction>(bad).is_err());
}
