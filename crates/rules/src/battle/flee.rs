//! 도주 시작 판정과 사기 (D-016): 고정 임계가 아니라 HP 비율·사기에 따른 틱별 확률이다.

use super::constants::{
    ALLY_FLEE_RULE_VERSION, ARMY_MORALE_FLEE_MAX, ARMY_MORALE_FLEE_MIN, ARMY_MORALE_PIVOT,
    FLEE_BELOW_HOSTILE, FLEE_BELOW_PROVOKED, FLEE_HP_WEIGHT, FLEE_MAX_CHANCE_PER_TICK,
    FLEE_MAX_CHANCE_PER_TICK_ALLY, FLEE_MAX_CHANCE_PER_TICK_V20, FLEE_MORALE_WEIGHT,
    MORALE_LOSS_ALLY_LOST, MORALE_LOSS_PER_DAMAGE_RATIO, MORALE_MAX, MORALE_RECOVERY_PER_TICK,
    TIMIDITY_BASE, TIMIDITY_RULE_VERSION,
};
use super::state::{BattleState, Combatant};
use super::types::Side;
use crate::random::RandomSource;

impl Combatant {
    /// 도주 판정 대상인지: 전투에 남은 비플레이어 유닛 중 아직 도주하지 않은 유닛.
    fn can_start_fleeing(&self) -> bool {
        self.is_active() && !self.is_player_character && !self.fleeing
    }

    /// 이번 틱에 도주를 시작할 확률. 임계 이상의 HP 면 0, 아래로 내려갈수록 HP 부족분과
    /// 사기 하락분에 비례해 커진다. 20 부터 적(적대 진영)은 임계가 태도로 정해지고 확률에 종별 겁이
    /// 곱해진다 (겁 0 이면 도주하지 않는다). 22 부터 아군 비플레이어 유닛도 같은 식이되 임계는 정책 `retreat_below`, 상한 0.09, 확률에 부대 사기·통솔 보정(`flee_scale`)이 곱해진다. 그 아래 버전의 아군은 옛 식이다.
    pub fn flee_chance(&self, rule_version: u32) -> f64 {
        let timid = rule_version >= TIMIDITY_RULE_VERSION && self.side == Side::Hostile;
        let threshold = match (timid, self.provoked) {
            (false, _) => self.policy.retreat_below,
            (true, true) => FLEE_BELOW_PROVOKED,
            (true, false) => FLEE_BELOW_HOSTILE,
        };
        let hp_ratio = self.hp_ratio();
        if threshold <= 0.0 || hp_ratio >= threshold {
            return 0.0;
        }
        let hp_pressure = (threshold - hp_ratio) / threshold;
        let morale_pressure = 1.0 - self.morale.clamp(0.0, MORALE_MAX);
        let pressure = FLEE_HP_WEIGHT * hp_pressure + FLEE_MORALE_WEIGHT * morale_pressure;
        let ally = rule_version >= ALLY_FLEE_RULE_VERSION && self.side == Side::Allied;
        if !timid && !ally {
            return (FLEE_MAX_CHANCE_PER_TICK * pressure).clamp(0.0, FLEE_MAX_CHANCE_PER_TICK);
        }
        let temper = f64::from(self.timidity) / f64::from(TIMIDITY_BASE);
        if ally {
            let cap = FLEE_MAX_CHANCE_PER_TICK_ALLY;
            return (FLEE_MAX_CHANCE_PER_TICK_V20 * pressure * temper * self.flee_scale)
                .clamp(0.0, cap);
        }
        (FLEE_MAX_CHANCE_PER_TICK_V20 * pressure * temper).clamp(0.0, FLEE_MAX_CHANCE_PER_TICK_V20)
    }
}

/// `index` 유닛의 사기를 조금 회복하고, 확률이 있으면 난수를 한 번 뽑아 도주를 시작시킨다.
/// 확률이 0 이면 난수를 쓰지 않는다 (평소 전투의 난수 순서를 건드리지 않는다).
pub(super) fn roll_flee(state: &mut BattleState, index: usize) {
    let unit = &mut state.units[index];
    unit.morale = (unit.morale + MORALE_RECOVERY_PER_TICK).min(MORALE_MAX);
    if !unit.can_start_fleeing() {
        return;
    }
    let chance = unit.flee_chance(state.rule_version);
    if chance > 0.0 && state.rng.next_unit() < chance {
        state.units[index].fleeing = true;
    }
}

/// `target` 이 받은 피해 `dealt` 만큼 사기를 깎는다.
pub(super) fn lose_morale_to_damage(state: &mut BattleState, target: usize, dealt: u32) {
    let unit = &mut state.units[target];
    if unit.stats.max_hp == 0 {
        return;
    }
    let loss = MORALE_LOSS_PER_DAMAGE_RATIO * f64::from(dealt) / f64::from(unit.stats.max_hp);
    unit.morale = (unit.morale - loss).max(0.0);
}

/// `side` 의 유닛 하나가 쓰러지거나 이탈했을 때 같은 편의 다른 유닛 사기를 깎는다.
pub(super) fn lose_morale_to_ally_loss(state: &mut BattleState, side: Side, lost: usize) {
    for (i, unit) in state.units.iter_mut().enumerate() {
        if i != lost && unit.side == side && unit.is_active() {
            unit.morale = (unit.morale - MORALE_LOSS_ALLY_LOST).max(0.0);
        }
    }
}

/// 부대 평균 사기(0~100)에 따른 아군 도주 보정 `clamp(1 + (60 − 평균) ÷ 100, 0.7, 1.4)`. 평균을 모르면 기준값이라 1이다.
pub(super) fn army_morale_multiplier(average: Option<u32>) -> f64 {
    let average = average.map_or(ARMY_MORALE_PIVOT, f64::from);
    (1.0 + (ARMY_MORALE_PIVOT - average) / 100.0).clamp(ARMY_MORALE_FLEE_MIN, ARMY_MORALE_FLEE_MAX)
}

/// 플레이어 통솔(0~100)에 따른 아군 도주 보정. 통솔의 정의(D-157)가 소유자 결정 대기라 지금은 항상 1이다.
/// 결정되면 여기만 `1.3 − 0.6 × 통솔 ÷ 100` (0.7~1.3) 으로 채운다.
pub(super) fn leadership_multiplier(_leadership: Option<u32>) -> f64 {
    1.0
}
