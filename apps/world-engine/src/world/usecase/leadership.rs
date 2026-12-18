//! 통솔 연결 (design/34 H-2, D-162): 전투가 끝날 때 확정된 기록으로 값을 한 번 갱신하고, 전투 시작·정산에서 종류별 효과를 읽는다.
//! 값은 어디에도 내보내지 않는다 (스냅샷 `army.leadership_tier`·이벤트 `leadership_tier_changed` 의 단계 번호만).
//! 규칙(갱신 식·효과 함수)은 `rules::leadership` 이고 여기는 상태·접속 판정·이벤트만 맡는다.

use living_world_domain::character::SECONDS_PER_DAY;
use living_world_domain::unit::Unit;
use living_world_protocol::EventBody;
use living_world_rules::battle::{BattleOutcome, Side};
use living_world_rules::leadership::{
    BattleDigest, BattleResult, apply_battle, enemy_key, led_scale,
};

use super::emit::emit;
use crate::battle::BattleReport;
use crate::world::types::WorldState;

/// 단계가 바뀔 때 보이는 문구 (가칭, design/34 H-2). 클라이언트 문구와 같은 5단계다.
const TIER_PHRASES: [&str; 5] = [
    "부대가 아직 당신의 지휘에 서툴다.",
    "부대가 지시에 따르기 시작했다.",
    "부대의 손발이 맞아 간다.",
    "부대가 당신을 믿고 따른다.",
    "부대가 한 몸처럼 움직인다.",
];

/// 전투를 시작한 조우의 요약: 종료 훅이 조우를 비우기 전에 잡아 둔다.
#[derive(Debug, Clone, Copy)]
pub(super) struct Foe {
    level: u32,
    key: u64,
}

impl Foe {
    /// 진행 중인 조우에서 적 레벨·구성 키를 구한다 (조우가 없으면 `None`).
    pub(super) fn of(state: &WorldState) -> Option<Foe> {
        let encounter = state.encounter.as_ref()?;
        Some(Foe {
            level: encounter.level,
            key: enemy_key(&encounter.species.0, encounter.count),
        })
    }
}

/// 지금 거친 단계 (0~4). 스냅샷에 나가는 값이다.
pub(super) fn tier(state: &WorldState) -> u8 {
    state.character.leadership.tier
}

/// `λ × s`: 통솔 값과 지휘 유닛 수(`units`)·지휘 상한에서 구한다 (0~1).
pub(super) fn led(state: &WorldState, units: usize) -> f64 {
    led_scale(
        state.character.leadership.value,
        units,
        state.army.capacity(),
    )
}

/// 효과를 받는 유닛: 출전 순서로 앞의 지휘 상한 명 (대규모 전투 폭주 방지, 파티의 다른 플레이어·플레이어 본인은 부대 유닛이 아니라 들어오지 않는다).
pub(super) fn within_cap<'a>(
    state: &WorldState,
    units: impl Iterator<Item = &'a Unit>,
) -> Vec<&'a Unit> {
    units.take(state.army.capacity()).collect()
}

/// 전투 하나를 통솔에 반영한다. 접속 중에 끝난 전투만 세고 (D-144 B), 판정이 없는 전투(무승부)와 참가 유닛이 없는 전투는 값을 바꾸지 않는다.
/// 같은 전투는 한 번만 센다. 단계가 바뀌면 `leadership_tier_changed` 를 남긴다.
pub(super) fn settle(state: &mut WorldState, report: &BattleReport, foe: Option<Foe>) {
    let Some(foe) = foe else { return };
    let result = match &report.state.outcome {
        Some(BattleOutcome::Victory(_)) => BattleResult::Victory,
        Some(BattleOutcome::Fled) => BattleResult::Fled,
        Some(BattleOutcome::Defeat(_)) => BattleResult::Defeat,
        Some(BattleOutcome::Draw) | None => return,
    };
    let battle = report.state.battle_id.0;
    if !state.signal.connected() || battle <= state.character.leadership.last_battle {
        return;
    }
    let (mut dealt, mut taken, mut units, mut downed) = (0u64, 0u64, 0u32, 0u32);
    for fighter in report
        .state
        .units
        .iter()
        .filter(|unit| unit.side == Side::Allied)
    {
        dealt += u64::from(fighter.damage_dealt);
        taken += u64::from(fighter.damage_taken);
        if !fighter.is_player_character {
            units += 1;
            downed += u32::from(fighter.hp == 0);
        }
    }
    let digest = BattleDigest {
        damage_dealt: dealt,
        damage_taken: taken,
        units,
        downed,
        result,
        enemy_level: foe.level,
        player_level: state.character.level,
        ticks: report.end.tick,
        enemy_key: foe.key,
        day: state.activity_time.0 / SECONDS_PER_DAY,
    };
    if units == 0 {
        return;
    }
    state.character.leadership.last_battle = battle;
    if let Some((previous, tier)) = apply_battle(&mut state.character.leadership, &digest) {
        emit(
            state,
            TIER_PHRASES[usize::from(tier).min(TIER_PHRASES.len() - 1)].to_owned(),
            EventBody::LeadershipTierChanged { tier, previous },
        );
    }
}
