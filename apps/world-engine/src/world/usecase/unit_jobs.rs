//! 용병·사병의 직업 승급 (design/33 "용병·사병의 직업"): `promote_unit`.
//! 서버만 직업과 값을 바꾼다. 승급은 확정이고 되돌릴 수 없다 (직업 변경은 없다). 같은 요청의 재전송은 `act` 의 멱등 키가
//! 첫 응답을 돌려줘 골드를 두 번 내지 않는다. 전투 중 거절(`IN_BATTLE`)은 `act` 가, 던전 안 거절은 `dungeon::locks` 가
//! 먼저 한다.

use living_world_domain::EntityId;
use living_world_domain::unit::unit_job;
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, ErrorCode, EventBody,
};
use living_world_rules::army::{PromoteError, check_promote, promote_unit};

use super::change::Rejection;
use super::emit::emit;
use super::{narration, recovery, view};
use crate::clock::ClockReading;
use crate::world::types::WorldState;

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    action == ActionId::PromoteUnit
}

/// 지금 승급할 수 있는 유닛이 있는가: 레벨·골드·희귀도 상한을 모두 채운다. 던전 안에서는 거절되므로 던전 밖 목록에만 넣는다.
pub(super) fn available(state: &WorldState) -> Option<ActionId> {
    state
        .army
        .units()
        .iter()
        .any(|unit| check_promote(unit, &state.catalog.unit_jobs, state.character.gold).is_ok())
        .then_some(ActionId::PromoteUnit)
}

/// 승급하고 응답을 만든다. 거절이면 상태는 그대로다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<ActionAccepted, Rejection> {
    let id = request
        .target_id
        .as_deref()
        .and_then(|raw| raw.parse::<u64>().ok())
        .map(EntityId)
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "부대에 없는 유닛이다"))?;
    let unit = state
        .army
        .get(id)
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "부대에 없는 유닛이다"))?;
    // 거절은 상태를 건드리기 전에 판정한다.
    check_promote(unit, &state.catalog.unit_jobs, state.character.gold)
        .map_err(|error| rejection(&error))?;
    // 최대 HP 가 바뀌니 회복분을 먼저 확정한다.
    recovery::commit(state, now.game_time);
    let unit = state
        .army
        .get(id)
        .cloned()
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "부대에 없는 유닛이다"))?;
    let jobs = &state.catalog.unit_jobs;
    let promotion = promote_unit(
        &unit,
        jobs,
        state.character.gold,
        &state.catalog.variant_traits,
    )
    .map_err(|error| rejection(&error))?;
    let name_of =
        |job: &str| unit_job(jobs, job).map_or_else(|| job.to_owned(), |row| row.name.clone());
    let text = narration::unit_promoted(
        &promotion.unit.name,
        &name_of(&promotion.from_job),
        &name_of(&promotion.to_job),
        promotion.gold_spent,
    );
    let event = EventBody::UnitPromoted {
        unit_id: id,
        from_job: promotion.from_job.clone(),
        to_job: promotion.to_job.clone(),
        gold_spent: promotion.gold_spent,
        changes: promotion.changes.clone(),
    };
    state.character.gold = promotion.gold;
    if let Some(slot) = state.army.get_mut(id) {
        *slot = promotion.unit;
    }
    emit(state, text, event);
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

fn rejection(error: &PromoteError) -> Rejection {
    let code = match error {
        PromoteError::NoJob | PromoteError::AtLineEnd | PromoteError::RarityCap { .. } => {
            ErrorCode::InvalidAction
        }
        PromoteError::LevelTooLow { .. } => ErrorCode::LevelTooLow,
        PromoteError::NotEnoughGold { .. } => ErrorCode::NotEnoughGold,
    };
    Rejection::new(code, error.to_string())
}
