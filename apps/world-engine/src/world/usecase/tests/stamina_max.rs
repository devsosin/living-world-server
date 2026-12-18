//! 스태미나 최대치는 `60 + 5 × 체력` + 걷기 단련 가산이다 (#403, design/33). 최대치가 늘어도 현재값은 그대로다.

use living_world_domain::character::Stamina;
use living_world_domain::time::GameTime;

use super::outcome::world;
use crate::world::usecase::stamina;

#[test]
fn the_max_follows_vitality_and_walking_but_never_refills_for_free() {
    let mut state = world("wolf");
    state.travel = None;
    let vitality = state.character.stat_totals(state.character.level).vitality;
    let base = 60 + 5 * vitality;
    let now = GameTime(0);
    state.stamina_mark = now;
    state.character.stamina = Some(Stamina {
        current: 40,
        max: 100,
    });
    let fitted = stamina::current(&state, now);
    assert_eq!((fitted.current, fitted.max), (40, base));

    state.character.allocated.vitality += 4;
    state.character.passives.walking_seconds = 9_000 * 60;
    let raised = stamina::current(&state, now);
    assert_eq!((raised.current, raised.max), (40, base + 20 + 16));
}

#[test]
fn a_character_without_a_record_starts_full_at_the_formula_max() {
    let mut state = world("wolf");
    state.travel = None;
    state.character.stamina = None;
    state.stamina_mark = GameTime(0);
    let full = stamina::current(&state, GameTime(0));
    assert_eq!(full.current, full.max);
}

#[test]
fn a_lowered_max_cuts_the_current_value() {
    let mut state = world("wolf");
    state.travel = None;
    state.stamina_mark = GameTime(0);
    state.character.stamina = Some(Stamina {
        current: 500,
        max: 500,
    });
    let fitted = stamina::current(&state, GameTime(0));
    assert!(fitted.current <= fitted.max && fitted.max < 500);
}
