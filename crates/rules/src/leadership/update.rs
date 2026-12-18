//! 전투가 끝날 때 한 번 통솔을 갱신한다 (design/34 H-2 "갱신 규칙"): 확정된 전투 기록의 요약만 입력이라 재생·재시작에서도 같은 값이다.

use living_world_domain::character::{Leadership, RECENT_BATTLE_KEYS};

use super::constants::{
    ALPHA, DAILY_CAP, FRESHNESS_FLOOR, FRESHNESS_STEP, HARD_FOE_LEVEL_GAP, LEVEL_FACTOR_DOWN_MIN,
    LEVEL_FACTOR_DOWN_STEP, LEVEL_FACTOR_UP_MAX, LEVEL_FACTOR_UP_STEP, RATIO_FLOOR, RATIO_SPAN,
    RESULT_FLED, SHORT_BATTLE_TICKS, SHORT_BATTLE_WEIGHT, STEP_LIMIT, TARGET_FLOOR, TARGET_SPAN,
    UNIT_COUNT_BASE, UNIT_COUNT_STEP, WEIGHT_DAMAGE, WEIGHT_LOSS, WEIGHT_RESULT,
};
use super::tier::next_tier;

/// 전투 결과 (통솔이 세는 것만).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleResult {
    Victory,
    Fled,
    Defeat,
}

/// 끝난 전투 하나의 요약. 피해는 플레이어와 **본인 부대**의 실제로 깎은 HP 합이다 (파티의 다른 플레이어와 그 유닛은 뺀다).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleDigest {
    /// 가한 피해 (초과 피해 제외).
    pub damage_dealt: u64,
    /// 받은 피해.
    pub damage_taken: u64,
    /// 참가한 부대 유닛 수 (1 이상이어야 센다).
    pub units: u32,
    /// 그중 전투불능이 된 유닛 수.
    pub downed: u32,
    pub result: BattleResult,
    pub enemy_level: u32,
    pub player_level: u32,
    /// 전투가 끝난 틱.
    pub ticks: u32,
    /// 적 구성 키 (같은 싸움 반복 판정).
    pub enemy_key: u64,
    /// 전투가 끝난 게임 날짜.
    pub day: u64,
}

/// 레벨 차 배수 `f(d)` (design/34 F 절). `d` = 적 레벨 − 플레이어 레벨.
pub fn level_factor(gap: i64) -> f64 {
    if gap >= 0 {
        (1.0 + LEVEL_FACTOR_UP_STEP * gap as f64).min(LEVEL_FACTOR_UP_MAX)
    } else {
        (1.0 + LEVEL_FACTOR_DOWN_STEP * gap as f64).max(LEVEL_FACTOR_DOWN_MIN)
    }
}

/// 전투 하나로 통솔을 갱신하고 단계가 바뀌었으면 `(이전, 이후)` 를 돌려준다. 호출자가 접속 규칙(D-144 B)·유닛 참가를 이미 확인했다.
pub fn apply_battle(state: &mut Leadership, digest: &BattleDigest) -> Option<(u8, u8)> {
    if digest.units == 0 {
        return None;
    }
    if state.day != digest.day {
        state.day = digest.day;
        state.day_up = 0.0;
        state.day_down = 0.0;
    }
    let target = target_of(digest);
    let weight = weight_of(state, digest);
    let mut delta = ALPHA * weight * (target - state.value);
    let hard_foe =
        i64::from(digest.enemy_level) - i64::from(digest.player_level) >= HARD_FOE_LEVEL_GAP;
    if delta < 0.0 && digest.result == BattleResult::Defeat && hard_foe {
        delta /= 2.0;
    }
    delta = delta.clamp(-STEP_LIMIT, STEP_LIMIT);
    delta = if delta > 0.0 {
        delta.min((DAILY_CAP - state.day_up).max(0.0))
    } else {
        delta.max(-(DAILY_CAP - state.day_down).max(0.0))
    };
    if delta > 0.0 {
        state.day_up += delta;
    } else {
        state.day_down -= delta;
    }
    state.value = (state.value + delta).clamp(0.0, 100.0);
    state.recent.push(digest.enemy_key);
    if state.recent.len() > RECENT_BATTLE_KEYS {
        let excess = state.recent.len() - RECENT_BATTLE_KEYS;
        state.recent.drain(..excess);
    }
    let before = state.tier;
    state.tier = next_tier(before, state.value);
    (state.tier != before).then_some((before, state.tier))
}

/// 목표값 `T = 100 × clamp((p − 0.3) ÷ 0.6, 0, 1)`, `p = 0.55 s_r + 0.25 s_loss + 0.20 s_out`.
fn target_of(digest: &BattleDigest) -> f64 {
    let total = digest.damage_dealt + digest.damage_taken;
    let ratio = if total == 0 {
        0.0
    } else {
        digest.damage_dealt as f64 / total as f64
    };
    let damage = ((ratio - RATIO_FLOOR) / RATIO_SPAN).clamp(0.0, 1.0);
    let loss = 1.0 - f64::from(digest.downed.min(digest.units)) / f64::from(digest.units);
    let result = match digest.result {
        BattleResult::Victory => 1.0,
        BattleResult::Fled => RESULT_FLED,
        BattleResult::Defeat => 0.0,
    };
    let p = WEIGHT_DAMAGE * damage + WEIGHT_LOSS * loss + WEIGHT_RESULT * result;
    100.0 * ((p - TARGET_FLOOR) / TARGET_SPAN).clamp(0.0, 1.0)
}

/// 전투 가중 `w = n_보정 × f(d) × 신선도 × 길이`.
fn weight_of(state: &Leadership, digest: &BattleDigest) -> f64 {
    let units = (UNIT_COUNT_BASE + UNIT_COUNT_STEP * f64::from(digest.units - 1)).min(1.0);
    let gap = i64::from(digest.enemy_level) - i64::from(digest.player_level);
    let repeats = state
        .recent
        .iter()
        .filter(|key| **key == digest.enemy_key)
        .count();
    let fresh = (1.0 / (1.0 + FRESHNESS_STEP * repeats as f64)).max(FRESHNESS_FLOOR);
    let length = if digest.ticks < SHORT_BATTLE_TICKS {
        SHORT_BATTLE_WEIGHT
    } else {
        1.0
    };
    units * level_factor(gap) * fresh * length
}

/// 적 구성 키: 종 ID 와 마릿수의 FNV-1a 해시 (같은 싸움 반복 판정, 저장된 키는 재시작 뒤에도 같다).
pub fn enemy_key(species: &str, count: u32) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    species
        .bytes()
        .chain(count.to_le_bytes())
        .fold(OFFSET, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(PRIME)
        })
}
