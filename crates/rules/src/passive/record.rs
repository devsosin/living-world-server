//! 활동 카운터를 올리는 한 곳. 서버가 확정한 사건만 넣는다 (클라이언트·AI 는 카운터를 못 바꾼다).

use living_world_domain::character::{
    Character, PassiveDef, PassiveKind, SECONDS_PER_DAY, WeaponProficiency,
};
use living_world_domain::item::WeaponType;
use living_world_domain::time::GameTime;

/// 단련 단계가 올랐다 (`passive_level_up`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassiveUp {
    pub id: &'static str,
    pub level: u32,
}

/// 걷기·달리기 게임 초를 `at` 시각(이동이 끝난 때)의 게임 날짜 일 상한 안에서 걷기 카운터에 올린다.
/// 단계가 올랐으면 `PassiveUp`, 그리고 일 상한 안에서 실제로 센 가중 게임 초(수련의 체력 막대가 같은 값을 쓴다)를 돌려준다.
pub fn record_walk(
    character: &mut Character,
    at: GameTime,
    walk_seconds: u64,
    run_seconds: u64,
) -> (Option<PassiveUp>, u64) {
    let mut counted = 0;
    let up = raised(character, PassiveKind::Walking, |c| {
        counted = c
            .passives
            .add_walking(at.0 / SECONDS_PER_DAY, walk_seconds, run_seconds);
    });
    (up, counted)
}

/// 한 전투에서 실제 피해를 입은 횟수를 맷집 카운터에 올린다 (전투당 상한).
pub fn record_hits_taken(character: &mut Character, hits: u32) -> Option<PassiveUp> {
    raised(character, PassiveKind::Toughness, |c| {
        c.passives.add_toughness(hits);
    })
}

/// 해당 계열 무기로 적중한 횟수를 쌓고, 단계가 올랐으면 새 단계를 돌려준다.
/// 계열을 처음 쓰면 숙련 1 이 생긴다(그 적중은 이미 센다).
pub fn record_weapon_hits(character: &mut Character, weapon: WeaponType, hits: u32) -> Option<u32> {
    let index = match character
        .weapon_proficiency
        .iter()
        .position(|p| p.weapon_type == weapon)
    {
        Some(index) => index,
        None => {
            character.weapon_proficiency.push(WeaponProficiency {
                weapon_type: weapon,
                counter: 0,
            });
            character.weapon_proficiency.len() - 1
        }
    };
    let entry = &mut character.weapon_proficiency[index];
    let def = PassiveDef::weapon(weapon);
    let before = def.level(entry.counter);
    entry.counter = entry.counter.saturating_add(hits);
    let after = def.level(entry.counter);
    (after > before).then_some(after)
}

fn raised(
    character: &mut Character,
    kind: PassiveKind,
    change: impl FnOnce(&mut Character),
) -> Option<PassiveUp> {
    let before = character.passives.level(kind);
    change(character);
    let after = character.passives.level(kind);
    (after > before).then(|| PassiveUp {
        id: PassiveDef::of(kind).id,
        level: after,
    })
}
