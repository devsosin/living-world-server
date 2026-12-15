//! 전투 시작 정보의 외형 단서 (스프라이트 선택용, open-questions 126).

use living_world_domain::ids::{ItemId, MonsterSpeciesId};
use living_world_domain::unit::UnitKind;
use living_world_protocol::{BattleStartInfo, UnitAppearance, WeaponType};
use living_world_rules::battle::start_battle;
use living_world_rules::encounter::battle_terrain;
use living_world_rules::movement::resting_point;

use super::outcome::{soldier, world};
use crate::world::usecase::engage::setup::prepare;

#[test]
fn every_participant_carries_its_species_job_weapon_or_mercenary_look() {
    let mut state = world("orc_scout");
    state.character.equipment.weapon = Some(ItemId::new("hunting_bow"));
    let mut hired = soldier(501);
    hired.kind = UnitKind::Mercenary;
    state.army.try_add(hired).unwrap();
    let mut pet = soldier(502);
    pet.kind = UnitKind::CapturedMonster {
        species: MonsterSpeciesId::new("wolf"),
    };
    state.army.try_add(pet).unwrap();
    let setup = prepare(&mut state).unwrap().setup;
    let info = BattleStartInfo::from(&start_battle(setup).unwrap());
    let look = |id: u64| {
        info.units
            .iter()
            .find(|unit| unit.id.0 == id)
            .and_then(|unit| unit.appearance.clone())
            .unwrap_or_else(|| panic!("{id} 의 외형이 없다"))
    };
    let player = look(1);
    assert_eq!(player.weapon_type, Some(WeaponType::Bow));
    assert!(player.species.is_none() && player.mercenary.is_none());
    assert_eq!(
        look(501),
        UnitAppearance {
            mercenary: Some(true),
            ..UnitAppearance::default()
        }
    );
    assert_eq!(look(502).species, Some(MonsterSpeciesId::new("wolf")));
    assert_eq!(
        look(1_000_001).species,
        Some(MonsterSpeciesId::new("orc_scout"))
    );
}

#[test]
fn battle_start_carries_the_background_terrain_of_the_stopped_position() {
    let mut state = world("orc_scout");
    let setup = prepare(&mut state).unwrap().setup;
    let info = BattleStartInfo::from(&start_battle(setup).unwrap());
    let expected = battle_terrain(
        &state.map,
        resting_point(&state.map, &state.character.position).unwrap(),
        false,
    );
    assert!(expected.is_some());
    assert_eq!(info.setting.map(|setting| setting.terrain), expected);
}
