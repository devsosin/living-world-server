use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::time::GameTime;
use living_world_domain::unit::{Army, PendingTamed, Unit, UnitKind, UnitStatus};

use crate::actions::*;
use crate::state::Engagement;
use crate::tests::{character_at, line_map};

fn unit(id: u64) -> Unit {
    Unit {
        id: EntityId(id),
        name: format!("u{id}"),
        kind: UnitKind::CapturedMonster {
            species: MonsterSpeciesId::new("wolf"),
        },
        stats: Attributes {
            max_hp: 10,
            max_mp: 0,
            attack: 1,
            defense: 1,
            accuracy: 1,
            evasion: 1,
        },
        hp: 10,
        status: UnitStatus::Ready,
        growth: Default::default(),
        upkeep: Default::default(),
        sheet: Default::default(),
    }
}

fn army_options(members: u64, held: &[u64], engagement: Engagement) -> Vec<ArmyOption> {
    let mut army = Army::empty();
    for id in 1..=members {
        army.try_add(unit(id)).unwrap();
    }
    let mut pending = PendingTamed::empty();
    for &id in held {
        pending.hold(unit(id)).unwrap();
    }
    let (map, character) = (line_map(), character_at("a"));
    available_actions(&ActionContext {
        map: &map,
        character: &character,
        army: &army,
        pending: &pending,
        engagement,
        battle: None,
        now: GameTime(0),
    })
    .into_iter()
    .filter_map(|o| match o {
        ActionOption::Army(option) => Some(option),
        _ => None,
    })
    .collect()
}

#[test]
fn solo_without_pending_offers_nothing() {
    assert!(army_options(0, &[], Engagement::Free).is_empty());
}

#[test]
fn room_offers_enlist_and_release_of_pending_then_member_release() {
    let id = EntityId;
    assert_eq!(
        army_options(1, &[20], Engagement::Free),
        vec![
            ArmyOption::EnlistPending { unit: id(20) },
            ArmyOption::ReleasePending { unit: id(20) },
            ArmyOption::ReleaseUnit { unit: id(1) },
        ]
    );
}

#[test]
fn full_army_offers_replace_per_member_instead_of_enlist() {
    let options = army_options(8, &[20], Engagement::Free);
    assert!(
        options
            .iter()
            .all(|o| !matches!(o, ArmyOption::EnlistPending { .. }))
    );
    let replaces = options
        .iter()
        .filter(|o| {
            matches!(
                o,
                ArmyOption::Replace {
                    pending: EntityId(20),
                    ..
                }
            )
        })
        .count();
    assert_eq!(replaces, 8);
    assert!(options.contains(&ArmyOption::ReleasePending { unit: EntityId(20) }));
}

#[test]
fn nothing_is_offered_during_combat() {
    assert!(army_options(8, &[20], Engagement::InCombat).is_empty());
}
