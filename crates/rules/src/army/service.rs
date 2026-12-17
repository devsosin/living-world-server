//! 유닛 복무 기록 쌓기 (design/34 D, D-147): 전투가 끝날 때 승전 참가·라인 주특기·보스 동행을 올린다.
//! 순수 계산이다: 서버가 처리한 전투 결과(`BattleCounters`)만 읽고 전투당 상한을 건다 (플레이어 수련과 같은 출처 규칙).

use living_world_domain::character::TOUGHNESS_BATTLE_CAP;
use living_world_domain::unit::{JobLine, Unit, UnitJobDef, unit_job};

/// 척후 라인의 회피 카운터가 한 전투에서 올리는 상한.
const EVADE_BATTLE_CAP: u32 = 20;
/// 마법 라인의 MP 스킬 카운터가 한 전투에서 올리는 상한.
const MP_SKILL_BATTLE_CAP: u32 = 15;

/// 유닛 한 명이 치른 전투의 요약 (전투 상태에서 뽑아 넘긴다).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitBattleLog {
    /// 이긴 전투에서 끝까지 쓰러지지 않고 남았다 (도주·패배·이탈은 아니다).
    pub won_standing: bool,
    /// 보스 방 전투였다.
    pub boss: bool,
    /// 일반 공격이 적중한 횟수 (근접).
    pub melee_hits: u32,
    /// 받은 공격 횟수.
    pub hits_taken: u32,
    /// 받은 일반 공격을 피한 횟수.
    pub evades: u32,
    /// MP 를 쓴 스킬 사용 횟수.
    pub mp_skill_uses: u32,
}

/// 이 라인의 주특기 카운터가 한 전투에서 올리는 양 (방패 30·척후 20·마법 15 상한, 검은 상한 없음).
pub fn line_gain(line: JobLine, log: &UnitBattleLog) -> u32 {
    match line {
        JobLine::Sword => log.melee_hits,
        JobLine::Shield => log.hits_taken.min(TOUGHNESS_BATTLE_CAP),
        JobLine::Scout => log.evades.min(EVADE_BATTLE_CAP),
        JobLine::Magic => log.mp_skill_uses.min(MP_SKILL_BATTLE_CAP),
    }
}

/// 전투 하나를 유닛의 복무 기록에 넣는다. 스탯 시트·직업이 없는 유닛(포획 몬스터·옛 유닛)은 건드리지 않는다.
/// 주특기는 이긴 전투가 아니어도 쌓인다 (싸운 만큼). 승전·보스는 `won_standing` 일 때만이다.
pub fn record_battle(unit: &mut Unit, jobs: &[UnitJobDef], log: &UnitBattleLog) {
    if !unit.sheet.is_active() {
        return;
    }
    let Some(line) = unit
        .sheet
        .job
        .as_deref()
        .and_then(|id| unit_job(jobs, id))
        .map(|row| row.line)
    else {
        return;
    };
    unit.sheet.service.add_line_count(line_gain(line, log));
    if log.won_standing {
        unit.sheet.service.record_win(log.boss);
    }
}
