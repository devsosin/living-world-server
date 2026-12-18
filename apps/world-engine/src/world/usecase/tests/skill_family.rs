//! 스킬은 장착 무기와 무관하게 자기 계열 공격 식을 쓴다: 로드아웃이 계열 공격값을 싣는다 (#387, 규칙 28).

use living_world_domain::EntityId;
use living_world_domain::character::WeaponProficiency;
use living_world_domain::ids::SkillId;
use living_world_domain::item::WeaponType;
use living_world_protocol::{ErrorCode, WeaponType as ProtocolWeapon};
use living_world_rules::battle::{
    Ability, AbilityGrant, BattleCommand, CommandError, start_battle, validate_command,
};
use living_world_rules::skill::skill_family_attack;

use super::outcome::world;
use crate::world::types::WorldState;
use crate::world::usecase::effective;
use crate::world::usecase::engage::setup::prepare;
use crate::world::usecase::skills::{catalog_view, loadout};

fn grant_attack(state: &WorldState, ability: Ability) -> Option<Option<u32>> {
    loadout(state)
        .grants
        .iter()
        .find(|grant| grant.ability == ability)
        .map(|grant| grant.attack)
}

#[test]
fn a_mage_holding_a_sword_casts_fireball_with_the_intellect_formula() {
    let mut state = world("wolf");
    let sword = state
        .catalog
        .items
        .iter()
        .find(|item| item.weapon_type == Some(WeaponType::Sword))
        .unwrap()
        .id
        .clone();
    state.character.equipment.weapon = Some(sword);
    state.character.allocated.intellect += 40;
    assert!(
        state
            .character
            .mastery_of(&SkillId::new("fireball"))
            .is_some()
    );
    let own = effective::stats(&state).attack;
    let fireball = grant_attack(&state, Ability::Fireball)
        .expect("화염구 로드아웃")
        .expect("지팡이 계열 공격값이 실린다");
    assert!(fireball > own, "{fireball} > {own}");
}

#[test]
fn a_skill_of_the_equipped_family_carries_no_override() {
    let mut state = world("wolf");
    let staff = state
        .catalog
        .items
        .iter()
        .find(|item| item.weapon_type == Some(WeaponType::Staff))
        .unwrap()
        .id
        .clone();
    state.character.equipment.weapon = Some(staff);
    assert_eq!(grant_attack(&state, Ability::Fireball), Some(None));
}

fn equip(state: &mut WorldState, family: WeaponType) {
    let weapon = state
        .catalog
        .items
        .iter()
        .find(|item| item.weapon_type == Some(family))
        .unwrap()
        .id
        .clone();
    state.character.equipment.weapon = Some(weapon);
}

fn discover(state: &mut WorldState, id: &str) {
    state.character.discover_skill(SkillId::new(id));
}

fn grant_of(state: &WorldState, ability: Ability) -> AbilityGrant {
    loadout(state)
        .grants
        .into_iter()
        .find(|grant| grant.ability == ability)
        .expect("로드아웃에 있다")
}

fn use_error(state: &mut WorldState, ability: Ability) -> Option<CommandError> {
    let battle = start_battle(prepare(state).unwrap().setup).unwrap();
    let command = BattleCommand::UseSkill {
        skill: ability,
        target: None,
    };
    validate_command(&battle, EntityId(1), &command).err()
}

#[test]
fn a_sword_technique_is_refused_with_a_bow() {
    let mut state = world("wolf");
    discover(&mut state, "power_strike");
    equip(&mut state, WeaponType::Bow);
    assert_eq!(
        grant_of(&state, Ability::PowerStrike).requires_weapon,
        Some(WeaponType::Sword)
    );
    let error = use_error(&mut state, Ability::PowerStrike).expect("거부");
    assert_eq!(
        error,
        CommandError::WeaponRequired {
            weapon: WeaponType::Sword
        }
    );
    assert_eq!(ErrorCode::from(error), ErrorCode::SkillWeaponRequired);
    let listed = catalog_view(&state)
        .into_iter()
        .find(|def| def.id.0 == "power_strike")
        .unwrap();
    assert!(!listed.usable);
    assert_eq!(listed.requires_weapon, Some(ProtocolWeapon::Sword));
}

#[test]
fn a_bow_technique_works_with_a_bow() {
    let mut state = world("wolf");
    discover(&mut state, "aimed_shot");
    equip(&mut state, WeaponType::Bow);
    assert_eq!(grant_of(&state, Ability::AimedShot).requires_weapon, None);
    assert_ne!(
        use_error(&mut state, Ability::AimedShot),
        Some(CommandError::WeaponRequired {
            weapon: WeaponType::Bow
        })
    );
    let listed = catalog_view(&state)
        .into_iter()
        .find(|def| def.id.0 == "aimed_shot")
        .unwrap();
    assert!(listed.usable);
    assert_eq!(listed.requires_weapon, Some(ProtocolWeapon::Bow));
}

#[test]
fn fireball_with_a_sword_uses_the_plain_intellect_formula_without_weapon_bonuses() {
    let mut state = world("wolf");
    state.character.allocated.intellect += 40;
    state.character.weapon_proficiency.clear();
    equip(&mut state, WeaponType::Sword);
    assert_eq!(grant_of(&state, Ability::Fireball).requires_weapon, None);
    let with_sword = grant_attack(&state, Ability::Fireball)
        .unwrap()
        .expect("지능 식 값이 실린다");
    // 검 숙련을 올려도 화염구 공격값은 변하지 않는다 (무기 숙련·단련은 주문에 안 얹힌다).
    state.character.weapon_proficiency.push(WeaponProficiency {
        weapon_type: WeaponType::Sword,
        counter: 100_000,
    });
    assert_eq!(
        grant_attack(&state, Ability::Fireball).unwrap(),
        Some(with_sword)
    );
    state.character.equipment.weapon = None;
    assert_eq!(
        skill_family_attack(&state.character, &state.catalog.items, WeaponType::Staff),
        with_sword,
        "맨손의 지능 식과 같다"
    );
}

#[test]
fn fireball_with_a_staff_keeps_the_staff_bonus() {
    let mut state = world("wolf");
    state.character.allocated.intellect += 40;
    equip(&mut state, WeaponType::Staff);
    assert_eq!(grant_attack(&state, Ability::Fireball), Some(None));
    let staff_attack = effective::stats(&state).attack;
    state.character.equipment.weapon = None;
    assert!(
        staff_attack
            > skill_family_attack(&state.character, &state.catalog.items, WeaponType::Staff),
        "지팡이의 장비 가산이 얹힌다"
    );
}
