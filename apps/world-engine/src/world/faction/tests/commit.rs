use living_world_domain::faction::Diplomacy;
use living_world_domain::ids::FactionId;
use living_world_rules::chief::{ChiefAction, ChiefError, SupplyKind};

use super::*;
use crate::world::faction::decision::{CommitError, commit};

fn id(name: &str) -> FactionId {
    FactionId::new(name)
}

#[test]
fn a_valid_proposal_spends_resources_and_changes_diplomacy() {
    let mut state = world();
    // 배가 찬 약탈 세력만 협상을 받는다.
    state
        .politics
        .faction_mut(&id("redfang_orcs"))
        .unwrap()
        .resources
        .food = 1_000;
    let regions = state.map.regions.clone();
    let effect = commit(
        &mut state.politics,
        &regions,
        &id("arden_kingdom"),
        &ChiefAction::Negotiate {
            target: id("redfang_orcs"),
        },
    )
    .unwrap();
    assert_eq!(effect.food_cost, 30);
    let arden = state.politics.faction(&id("arden_kingdom")).unwrap();
    assert_eq!(arden.resources.food, 770);
    for (a, b) in [
        ("arden_kingdom", "redfang_orcs"),
        ("redfang_orcs", "arden_kingdom"),
    ] {
        let faction = state.politics.faction(&id(a)).unwrap();
        assert_eq!(faction.diplomacy_with(&id(b)), Some(Diplomacy::Peace));
    }
}

#[test]
fn an_invalid_proposal_is_rejected_and_changes_nothing() {
    let mut state = world();
    let regions = state.map.regions.clone();
    let before = (state.politics.factions.clone(), state.state_version);
    // 평화인 상대는 공격할 수 없다.
    let peace = commit(
        &mut state.politics,
        &regions,
        &id("arden_kingdom"),
        &ChiefAction::Attack {
            target: id("merchant_league"),
        },
    );
    assert_eq!(
        peace,
        Err(CommitError::Rejected(ChiefError::WrongDiplomacy))
    );
    // 병력이 모자란 세력은 공격할 수 없다.
    let weak = commit(
        &mut state.politics,
        &regions,
        &id("merchant_league"),
        &ChiefAction::Attack {
            target: id("redfang_orcs"),
        },
    );
    assert!(matches!(
        weak,
        Err(CommitError::Rejected(ChiefError::NotEnoughTroops { .. }))
    ));
    // 모르는 세력.
    let unknown = commit(
        &mut state.politics,
        &regions,
        &id("ghosts"),
        &ChiefAction::Wait,
    );
    assert_eq!(unknown, Err(CommitError::UnknownFaction("ghosts".into())));
    assert_eq!(
        (state.politics.factions.clone(), state.state_version),
        before
    );
}

#[test]
fn food_supply_gains_food_for_troops() {
    let mut state = world();
    let regions = state.map.regions.clone();
    commit(
        &mut state.politics,
        &regions,
        &id("redfang_orcs"),
        &ChiefAction::Supply {
            kind: SupplyKind::Food,
        },
    )
    .unwrap();
    let orcs = state.politics.faction(&id("redfang_orcs")).unwrap();
    assert_eq!((orcs.resources.food, orcs.resources.troops), (270, 390));
}
