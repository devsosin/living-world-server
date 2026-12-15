//! 재시작으로 끊긴 전투의 종결 (D-018): 같은 시드면 같은 결과이고, 일반 종료 경로로 확정된다.

use living_world_domain::EntityId;
use living_world_domain::time::GameTime;
use living_world_protocol::{BattleId, Encounter, EventBody, EventSeq};

use crate::world::repository::builtin_state;
use crate::world::types::WorldState;
use crate::world::usecase::engage::setup::prepare;
use crate::world::usecase::resolve_interrupted;

const NOW: GameTime = GameTime(5_000);

/// 전투 시작 직후 저장된 모습: 조우가 있고 전투 ID·시드가 정해졌지만 전투 상태는 없다.
fn interrupted_world() -> WorldState {
    let mut state = builtin_state().unwrap();
    let species = state
        .catalog
        .species
        .iter()
        .find(|s| s.id.0 == "wolf")
        .unwrap()
        .clone();
    state.encounter = Some(Encounter {
        id: EntityId(1_000_001),
        species: species.id.clone(),
        name: species.name.clone(),
        tameable: true,
        count: 1,
        depth: 0,
        level: 1,
    });
    prepare(&mut state).unwrap();
    state.battle = Some(BattleId(state.last_battle));
    state
}

fn ended(state: &WorldState) -> Vec<EventBody> {
    state
        .events
        .since(EventSeq(0))
        .into_iter()
        .map(|event| event.body)
        .filter(|body| matches!(body, EventBody::BattleEnded(_)))
        .collect()
}

#[test]
fn an_interrupted_battle_is_finished_through_the_normal_end_path() {
    let mut state = interrupted_world();
    let report = resolve_interrupted(&mut state, NOW).expect("끊긴 전투가 있다");
    assert!(report.ticks > 0);
    assert_eq!(state.battle, None);
    assert_eq!(state.battle_seed, None);
    assert_eq!(state.encounter, None);
    assert!(state.encounter_cooldown_until.is_some());
    assert_eq!(ended(&state).len(), 1);
}

#[test]
fn the_same_saved_battle_gives_the_same_result() {
    let (mut a, mut b) = (interrupted_world(), interrupted_world());
    resolve_interrupted(&mut a, NOW);
    resolve_interrupted(&mut b, NOW);
    assert_eq!(ended(&a), ended(&b));
    assert_eq!(a.character.exp, b.character.exp);
    assert_eq!(a.character.hp, b.character.hp);
}

#[test]
fn without_an_interrupted_battle_nothing_happens() {
    let mut state = builtin_state().unwrap();
    assert_eq!(resolve_interrupted(&mut state, NOW), None);
    assert!(ended(&state).is_empty());
}
