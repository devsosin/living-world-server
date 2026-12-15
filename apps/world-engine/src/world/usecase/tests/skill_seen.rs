//! 적이 쓴 스킬은 발견(도감·이름·아이콘)만 되고 익힌 것이 아니다 (D-068, SRV-140·141).

use living_world_domain::character::codex_table;
use living_world_domain::ids::SkillId;
use living_world_protocol::{CodexDetail, EventBody, EventSeq, SkillSeenSource};
use living_world_rules::battle::{Ability, Side};

use super::outcome::{fight, world};
use crate::world::types::WorldState;
use crate::world::usecase::codex_view;
use crate::world::usecase::outcome::apply;
use crate::world::usecase::skills::catalog_view;

fn fresh() -> WorldState {
    let mut state = world("wolf");
    state.character.skills.clear();
    state.character.skill_progress.clear();
    state.codex = Default::default();
    state
}

fn seen_events(state: &WorldState) -> Vec<String> {
    state
        .events
        .since(EventSeq(0))
        .into_iter()
        .filter_map(|event| match event.body {
            EventBody::SkillSeen {
                skill,
                source: SkillSeenSource::Enemy,
            } => Some(skill.0),
            _ => None,
        })
        .collect()
}

/// 전투를 돌린 뒤 적이 `ability` 를 쓴 것으로 기록을 고쳐 정산한다 (지금 적은 카탈로그 스킬을 스스로 쓰지 않는다).
fn enemy_casts(state: &mut WorldState, ability: Ability) {
    let mut report = fight(state, &[]);
    for unit in report
        .state
        .units
        .iter_mut()
        .filter(|u| u.side == Side::Hostile)
    {
        unit.counters.uses[ability as usize] += 1;
    }
    apply(state, &report);
}

#[test]
fn an_enemy_skill_is_recorded_once_without_being_learned() {
    let mut state = fresh();
    enemy_casts(&mut state, Ability::Fireball);
    assert_eq!(seen_events(&state), ["fireball"]);
    assert!(state.codex.contains(codex_table::SKILLS, "fireball"));
    assert!(!state.character.has_skill(&SkillId::new("fireball")));
    assert!(
        state
            .character
            .mastery_of(&SkillId::new("fireball"))
            .is_none()
    );

    let mut again = state;
    again.encounter = None;
    let mut state = again;
    state.encounter = world("wolf").encounter;
    enemy_casts(&mut state, Ability::Fireball);
    assert_eq!(seen_events(&state), ["fireball"], "멱등");
}

#[test]
fn a_seen_skill_shows_name_and_icon_but_is_not_learned() {
    let mut state = fresh();
    enemy_casts(&mut state, Ability::Fireball);
    let defs = catalog_view(&state);
    let def = defs.iter().find(|def| def.id.0 == "fireball").unwrap();
    assert!(!def.learned);
    assert_eq!(def.icon.as_deref(), Some("9ea8a352c27f"));
    assert!(!def.name.is_empty());
    assert!(def.requirements.is_empty() && def.mastery_effects.is_empty());
    // 보지 못한 스킬은 계속 숨는다.
    assert!(defs.iter().all(|def| def.id.0 == "fireball"));
    // 도감에도 같은 정의가 실린다.
    let table = codex_view::table(&state, codex_table::SKILLS, None).unwrap();
    assert_eq!(table.entries.len(), 1);
    assert!(matches!(
        &table.entries[0].detail,
        CodexDetail::Skill { def } if !def.learned
    ));
}

#[test]
fn a_learned_skill_is_flagged_learned_with_its_icon() {
    let mut state = fresh();
    state.character.discover_skill(SkillId::new("guard"));
    let defs = catalog_view(&state);
    let guard = defs.iter().find(|def| def.id.0 == "guard").unwrap();
    assert!(guard.learned);
    assert_eq!(guard.icon.as_deref(), Some("55238e32b3c3"));
    assert!(!guard.requirements.is_empty());
}

#[test]
fn an_enemy_using_a_learned_skill_adds_nothing() {
    let mut state = fresh();
    state.character.discover_skill(SkillId::new("guard"));
    state.codex.record(codex_table::SKILLS, "guard");
    enemy_casts(&mut state, Ability::Guard);
    assert!(seen_events(&state).is_empty());
}
