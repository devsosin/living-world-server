//! 유닛별 전투 기록: 준·받은 피해 합, 부상, 이탈. 종료 틱에 결과와 함께 낸다.

use living_world_domain::EntityId;

use super::flee::{lose_morale_to_ally_loss, lose_morale_to_damage};
use super::outcome::BattleOutcome;
use super::state::{BattleState, Combatant};
use super::types::{Side, Tick};

/// 유닛 한 명의 전투 기록.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitRecord {
    pub id: EntityId,
    pub side: Side,
    pub damage_dealt: u32,
    pub damage_taken: u32,
    /// 부상 여부. 패배면 이탈하지 않은 비플레이어 아군(`DefeatPenalty::injured_units`),
    /// 아니면 쓰러진 비플레이어 아군.
    pub injured: bool,
    pub withdrawn: bool,
    /// 이탈한 틱 (이탈하지 않았으면 `None`).
    pub withdrawn_tick: Option<Tick>,
}

/// 공격자(`attacker`)가 대상(`target`)에게 `dealt` 만큼 피해를 입혔음을 HP 와 누적 기록에 반영한다.
pub(super) fn record_damage(state: &mut BattleState, attacker: usize, target: usize, dealt: u32) {
    state.units[target].hp -= dealt;
    let hp = state.units[target].hp;
    state.units[target].lowest_hp = state.units[target].lowest_hp.min(hp);
    state.units[target].damage_taken += dealt;
    state.units[attacker].damage_dealt += dealt;
    if dealt > 0 {
        state.spatial.damaged(&state.units, target);
    }
    lose_morale_to_damage(state, target, dealt);
    if dealt > 0 && state.units[target].hp == 0 {
        let side = state.units[target].side;
        lose_morale_to_ally_loss(state, side, target);
    }
}

/// 종료 시점의 유닛별 기록. 전투 시작 때 목록 순서(포획으로 빠진 유닛은 없다).
pub(super) fn unit_records(state: &BattleState, outcome: &BattleOutcome) -> Vec<UnitRecord> {
    let defeat = matches!(outcome, BattleOutcome::Defeat(_));
    state
        .units
        .iter()
        .map(|u| UnitRecord {
            id: u.id,
            side: u.side,
            damage_dealt: u.damage_dealt,
            damage_taken: u.damage_taken,
            injured: is_injured(u, defeat),
            withdrawn: u.is_withdrawn(),
            withdrawn_tick: u.withdrawn_at,
        })
        .collect()
}

fn is_injured(unit: &Combatant, defeat: bool) -> bool {
    unit.side == Side::Allied
        && !unit.is_player_character
        && !unit.is_withdrawn()
        && (defeat || !unit.is_alive())
}
