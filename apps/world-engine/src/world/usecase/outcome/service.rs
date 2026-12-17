//! 전투 결과가 출전한 부대 유닛의 복무 기록(승급 조건, D-147)에 주는 영향: 승전 참가·보스 동행·라인 주특기 카운터.
//! 서버가 처리한 전투 결과만 읽고, 승전은 승리 정산을 이번에 처음 냈을 때(전투 ID 당 한 번)만 센다.

use living_world_rules::army::{UnitBattleLog, record_battle};
use living_world_rules::battle::{Ability, BattleOutcome, Side};

use super::super::dungeon;
use crate::battle::BattleReport;
use crate::world::types::WorldState;

/// `won` 은 승리 정산을 이번에 처음 냈는지다. 도주·패배·이탈은 승전이 아니고, 쓰러진 유닛(HP 0)도 세지 않는다.
pub(super) fn settle(state: &mut WorldState, report: &BattleReport, won: bool) {
    let victory = won && matches!(report.state.outcome, Some(BattleOutcome::Victory(_)));
    let boss = victory && dungeon::boss_room(state).is_some();
    let config = &report.state.config;
    for fighter in report.state.units.iter().filter(|unit| {
        unit.side == Side::Allied && !unit.is_player_character && !unit.is_withdrawn()
    }) {
        let counters = &fighter.counters;
        let mp_skill_uses = Ability::ALL
            .into_iter()
            .filter(|ability| *ability != Ability::Tame)
            .filter(|ability| ability.spec_at(config, 1).mp_cost > 0)
            .map(|ability| counters.used(ability))
            .sum();
        let log = UnitBattleLog {
            won_standing: victory && fighter.is_alive(),
            boss,
            // 검 라인 주특기는 근접 적중이다: 강타 같은 스킬 적중도 일반 적중처럼 센다 (D-159).
            melee_hits: counters.attack_hits + counters.skill_hits,
            hits_taken: counters.hits_taken,
            evades: counters.evades,
            mp_skill_uses,
        };
        if let Some(unit) = state.army.get_mut(fighter.id) {
            record_battle(unit, &state.catalog.unit_jobs, &log);
        }
    }
}
