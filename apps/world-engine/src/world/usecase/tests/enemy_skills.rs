//! 적이 카탈로그 스킬을 실제 전투에서 쓴다 (D-081): `skill_seen`(D-068)과 `skill_learned`(D-080)가 실전에서 일어난다.

use living_world_domain::ids::{MonsterSpeciesId, SkillId};
use living_world_protocol::{BattleResult, EventBody, EventSeq, SkillSeenSource};
use living_world_rules::battle::Ability;

use super::outcome::{fight, world};
use crate::world::repository::builtin_state;
use crate::world::types::WorldState;
use crate::world::usecase::outcome::apply;

fn orc_with(skills: &[&str], hp: u32) -> WorldState {
    let mut state = world("orc_scout");
    state.character.skills.clear();
    state.character.skill_progress.clear();
    state.codex = Default::default();
    for def in state
        .catalog
        .species
        .iter_mut()
        .filter(|def| def.id == MonsterSpeciesId::new("orc_scout"))
    {
        def.skills = skills.iter().map(|s| (*s).to_owned()).collect();
        def.stats.max_hp = hp;
    }
    state
}

fn bodies(state: &WorldState) -> Vec<EventBody> {
    state
        .events
        .since(EventSeq(0))
        .into_iter()
        .map(|event| event.body)
        .collect()
}

#[test]
fn a_guarding_enemy_is_seen_and_the_skill_becomes_known() {
    let mut state = orc_with(&["guard"], 60);
    let report = fight(&mut state, &[]);
    assert!(matches!(report.end.result, BattleResult::Victory { .. }));
    apply(&mut state, &report);
    let log = bodies(&state);
    assert!(log.iter().any(|body| matches!(
        body,
        EventBody::SkillSeen { skill, source: SkillSeenSource::Enemy } if skill.0 == "guard"
    )));
    // 도감에 오른 뒤 플레이어가 그 스킬을 알게 된다 (발견 또는 익힘).
    assert!(state.character.has_skill(&SkillId::new("guard")));
}

#[test]
fn power_strike_is_learned_after_defeating_its_users_twice() {
    let mut state = orc_with(&["power_strike"], 60);
    let encounter = state.encounter.clone().unwrap();
    for round in 0..2 {
        let report = fight(&mut state, &[]);
        assert!(matches!(report.end.result, BattleResult::Victory { .. }));
        apply(&mut state, &report);
        let learned = bodies(&state).iter().any(
            |body| matches!(body, EventBody::SkillLearned { skill } if skill.0 == "power_strike"),
        );
        assert_eq!(learned, round == 1, "round {round}");
        state.encounter = Some(encounter.clone());
        state.character.hp = u32::MAX;
    }
    assert!(state.character.has_skill(&SkillId::new("power_strike")));
}

#[test]
fn an_enemy_without_skills_shows_nothing() {
    let mut state = orc_with(&[], 60);
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    assert!(
        !bodies(&state)
            .iter()
            .any(|body| matches!(body, EventBody::SkillSeen { .. }))
    );
}

#[test]
fn only_the_catalog_skills_named_by_the_species_are_seen() {
    let mut state = orc_with(&["power_strike"], 120);
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    let seen: Vec<String> = bodies(&state)
        .into_iter()
        .filter_map(|body| match body {
            EventBody::SkillSeen { skill, .. } => Some(skill.0),
            _ => None,
        })
        .collect();
    assert_eq!(seen, ["power_strike"]);
}

#[test]
fn every_species_skill_is_a_battle_skill_in_the_catalog() {
    let state = builtin_state().unwrap();
    for species in &state.catalog.species {
        for id in species.skills.iter().chain(&species.leader_skills) {
            assert!(Ability::parse_skill(id).is_some(), "{}: {id}", species.id.0);
            assert!(state.catalog.skills.iter().any(|def| def.id.0 == *id));
        }
        // 포획 가능한 야생 종은 고유 스킬과 겹치지 않게 카탈로그 스킬이 없다 (D-081).
        if species.capturable {
            assert!(species.skills.is_empty() && species.leader_skills.is_empty());
        }
    }
}
