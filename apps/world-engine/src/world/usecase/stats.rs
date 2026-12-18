//! 스탯 배분 (design/33 "포인트 배분"): `allocate_stat` 과 스냅샷의 스탯·능력치 구성.
//! 서버만 포인트를 쓰고 값을 바꾼다. 배분은 확정이고 되돌릴 수 없다(재분배 없음, D-126 C).

use living_world_domain::attributes::{AttributeEntry, StatEntry};
use living_world_domain::character::AllocateError;
use living_world_domain::stats::StatId;
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, ErrorCode, EventBody,
};
use living_world_rules::attributes::{
    attribute_entries, combat_entries, preview_allocation, stamina_entry, stat_entries,
};
use living_world_rules::skill::proficiency_bonus;
use serde_json::Value;

use super::change::Rejection;
use super::emit::emit;
use super::josa::{attach, i_ga};
use super::{recovery, view};
use crate::clock::ClockReading;
use crate::world::types::WorldState;

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    action == ActionId::AllocateStat
}

/// 배분할 수 있는가 (미배분 포인트가 있다). 전투 중 여부는 `view::available_ids` 가 따로 거른다.
pub(super) fn available(state: &WorldState) -> Option<ActionId> {
    (state.character.unspent_points > 0).then_some(ActionId::AllocateStat)
}

/// 포인트를 배분하고 응답을 만든다. 거절이면 상태는 그대로다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<ActionAccepted, Rejection> {
    if state.battle.is_some() || state.engaging {
        return Err(Rejection::new(
            ErrorCode::InBattle,
            "전투 중에는 배분할 수 없다",
        ));
    }
    let stat = parse_stat(request.target_id.as_deref())?;
    // 배분은 1포인트씩이다 (design/33 v0.5). 다른 `amount` 는 조용히 무시하지 않고 거절한다.
    if request.amount.is_some_and(|amount| amount != 1) {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "스탯은 한 번에 1포인트씩만 배분한다",
        ));
    }
    // 최대치가 바뀌니 회복분을 먼저 확정한다.
    recovery::commit(state, now.game_time);
    let weapon = state.character.weapon_type(&state.catalog.items);
    let proficiency = proficiency_bonus(&state.character, weapon);
    let changes = preview_allocation(&state.character, &state.catalog.items, proficiency, stat, 1);
    state
        .character
        .allocate_stat(stat)
        .map_err(|AllocateError::NoUnspentPoints| {
            Rejection::new(ErrorCode::NoUnspentPoints, "배분할 스탯 포인트가 모자라다")
        })?;
    let unspent_points = state.character.unspent_points;
    emit(
        state,
        stat_gain_text(stat),
        EventBody::StatAllocated {
            stat,
            unspent_points,
            changes,
        },
    );
    state.last_job += 1;
    Ok(ActionAccepted {
        action_job_id: ActionJobId(format!("job_{}", state.last_job)),
        game_start_seconds: None,
        game_end_seconds: None,
        real_duration_seconds: 0,
        state_version: state.state_version,
        available_actions: view::available_ids(state, now.game_time),
    })
}

/// 스냅샷 `base_stats`: 스탯 4종의 합계와 구성.
pub(super) fn stat_view(state: &WorldState) -> Vec<StatEntry> {
    stat_entries(&state.character)
}

/// 스냅샷 `attributes`: 능력치 6종·파생 3종·스태미나 최대치의 값과 구성 목록.
pub(super) fn attribute_view(state: &WorldState) -> Vec<AttributeEntry> {
    let weapon = state.character.weapon_type(&state.catalog.items);
    let mut entries = attribute_entries(
        &state.character,
        &state.catalog.items,
        proficiency_bonus(&state.character, weapon),
    );
    entries.extend(combat_entries(&state.character, &state.catalog.items));
    entries.push(stamina_entry(&state.character));
    entries
}

fn parse_stat(target: Option<&str>) -> Result<StatId, Rejection> {
    target
        .and_then(|raw| serde_json::from_value(Value::String(raw.to_owned())).ok())
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "알 수 없는 스탯이다"))
}

/// 스탯이 1 오른 결과 문장 (예: "민첩이 1 올랐습니다.").
pub(super) fn stat_gain_text(stat: StatId) -> String {
    format!("{} 1 올랐습니다.", attach(stat_label(stat), i_ga))
}

pub(super) fn stat_label(stat: StatId) -> &'static str {
    match stat {
        StatId::Str => "힘",
        StatId::Vit => "체력",
        StatId::Agi => "민첩",
        StatId::Int => "지능",
    }
}
