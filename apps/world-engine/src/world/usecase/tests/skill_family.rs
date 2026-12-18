//! 스킬은 장착 무기와 무관하게 자기 계열 공격 식을 쓴다: 로드아웃이 계열 공격값을 싣는다 (#387, 규칙 28).

use living_world_domain::ids::SkillId;
use living_world_domain::item::WeaponType;
use living_world_rules::battle::Ability;

use super::outcome::world;
use crate::world::types::WorldState;
use crate::world::usecase::effective;
use crate::world::usecase::skills::loadout;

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
