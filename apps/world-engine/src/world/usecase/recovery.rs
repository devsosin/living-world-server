//! HP·MP 장부 (D-020, D-025): 마지막으로 확정한 값(`character.hp`·`mp`, 부대 유닛 `hp`)에서 시간이 흐른 만큼
//! 회복한 값을 계산한다. 캐릭터와 유닛이 같은 비율을 쓴다: 쉬는 중이면 휴식 비율, 아니면 느린 자연 회복이다.
//! 확정은 쉬기 시작·끝, 조우(전투 시작)처럼 값의 기준이 바뀌는 순간에만 한다 (읽기만 하는 스냅샷은 확정하지 않는다).

use living_world_domain::character::Character;
use living_world_domain::time::GameTime;
use living_world_domain::unit::{Army, UnitStatus};
use living_world_rules::recovery::{NATURAL_PERMILLE, Vitals, unit_vitals, vitals_after};

use super::{effective, stamina};
use crate::world::types::WorldState;

/// `now` 의 HP·MP 와 최대치.
pub(in crate::world) fn current(state: &WorldState, now: GameTime) -> Vitals {
    let stats = effective::stats(state);
    let base = Vitals {
        hp: state.character.hp,
        mp: state.character.mp,
        max_hp: stats.max_hp,
        max_mp: stats.max_mp,
    };
    vitals_after(base, permille(state), elapsed(state, now))
}

/// `now` 의 부대 유닛별 HP 와 최대치 (부대 순서).
pub(in crate::world) fn units_current(state: &WorldState, now: GameTime) -> Vec<Vitals> {
    state
        .army
        .units()
        .iter()
        .map(|unit| {
            let base = unit_vitals(unit.hp, unit.stats.max_hp);
            vitals_after(base, permille(state), elapsed(state, now))
        })
        .collect()
}

/// `now` 의 부대: 유닛 HP 가 회복한 값이고, 회복해서 가득 찬 부상 유닛은 `Ready` 로 돌아온다 (D-025).
pub(in crate::world) fn army_at(state: &WorldState, now: GameTime) -> Army {
    let mut army = state.army.clone();
    let recovered = units_current(state, now);
    for (unit, vitals) in state.army.units().iter().zip(recovered) {
        if let Some(target) = army.get_mut(unit.id) {
            target.hp = vitals.hp;
            if vitals.hp > unit.hp && vitals.hp >= vitals.max_hp {
                target.status = UnitStatus::Ready;
            }
        }
    }
    army
}

/// 스냅샷·이동 계산에 쓰는 캐릭터: 스태미나와 HP·MP 가 `now` 의 값이다.
pub(in crate::world) fn character_at(state: &WorldState, now: GameTime) -> Character {
    let mut character = stamina::character_at(state, now);
    let vitals = current(state, now);
    character.hp = vitals.hp;
    character.mp = vitals.mp;
    character
}

/// `now` 까지 회복한 값(캐릭터와 부대 유닛)을 확정한다.
pub(in crate::world) fn commit(state: &mut WorldState, now: GameTime) {
    let vitals = current(state, now);
    state.army = army_at(state, now);
    state.character.hp = vitals.hp;
    state.character.mp = vitals.mp;
    touch(state, now);
}

/// HP·MP 를 다른 곳(전투 결과)에서 바꾼 뒤, 그 시각을 새 기준으로 삼는다.
pub(in crate::world) fn touch(state: &mut WorldState, now: GameTime) {
    state.vitals_mark = now.max(state.vitals_mark);
}

fn permille(state: &WorldState) -> u32 {
    state
        .rest
        .map_or(NATURAL_PERMILLE, |rest| rest.place.permille())
}

fn elapsed(state: &WorldState, now: GameTime) -> u64 {
    now.seconds_since(state.vitals_mark)
}
