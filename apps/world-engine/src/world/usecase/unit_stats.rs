//! 부대 유닛의 스탯 배분 (design/33 "부대 유닛의 스탯과 직업"): `allocate_unit_stat`.
//! 서버만 포인트를 쓰고 값을 바꾼다. 배분은 확정이고 되돌릴 수 없다. 한 번에 1포인트이고, 같은 요청의 재전송은
//! `act` 의 멱등 키가 첫 응답을 돌려줘 포인트를 두 번 쓰지 않는다. 전투 중 거절(`IN_BATTLE`)은 `act` 가, 던전 안 거절은
//! `dungeon::locks` 가 먼저 한다.

use living_world_domain::EntityId;
use living_world_domain::stats::StatId;
use living_world_domain::unit::UnitAllocateError;
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, ErrorCode, EventBody,
};
use living_world_rules::army::allocate_unit_stat;
use serde_json::Value;

use super::change::Rejection;
use super::emit::emit;
use super::stats::stat_label;
use super::{recovery, view};
use crate::clock::ClockReading;
use crate::world::types::WorldState;

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    action == ActionId::AllocateUnitStat
}

/// 배분할 수 있는 유닛이 있는가: 미배분 포인트가 있고 상한에 닿지 않은 스탯이 하나라도 있다.
/// 던전 안에서는 거절되므로 던전 밖 목록에만 넣는다.
pub(super) fn available(state: &WorldState) -> Option<ActionId> {
    state
        .army
        .units()
        .iter()
        .any(|unit| {
            let level = unit.growth.level_or_default();
            unit.sheet.unspent_points(level) > 0
                && unit
                    .sheet
                    .entries(level)
                    .is_some_and(|entries| entries.iter().any(|entry| !entry.capped))
        })
        .then_some(ActionId::AllocateUnitStat)
}

/// 포인트를 배분하고 응답을 만든다. 거절이면 상태는 그대로다.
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
        .filter(|id| state.army.contains(*id))
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "부대에 없는 유닛이다"))?;
    let stat = parse_stat(request.choice_id.as_deref())?;
    // 배분은 1포인트씩이다. 다른 `amount` 는 조용히 무시하지 않고 거절한다.
    if request.amount.is_some_and(|amount| amount != 1) {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "스탯은 한 번에 1포인트씩만 배분한다",
        ));
    }
    // 최대치가 바뀌니 회복분을 먼저 확정한다.
    recovery::commit(state, now.game_time);
    let traits = &state.catalog.variant_traits;
    let unit = state
        .army
        .get_mut(id)
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "부대에 없는 유닛이다"))?;
    let changes = allocate_unit_stat(unit, stat, traits).map_err(rejection)?;
    let unspent_points = unit.sheet.unspent_points(unit.growth.level_or_default());
    let text = format!("{}의 {} +1. 되돌릴 수 없다.", unit.name, stat_label(stat));
    emit(
        state,
        text,
        EventBody::UnitStatAllocated {
            unit_id: id,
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

fn rejection(error: UnitAllocateError) -> Rejection {
    match error {
        UnitAllocateError::NoStatSystem => Rejection::new(
            ErrorCode::InvalidAction,
            "이 유닛은 스탯을 배분하지 않는다 (스탯 체계가 없는 옛 유닛)",
        ),
        UnitAllocateError::NoUnspentPoints => {
            Rejection::new(ErrorCode::NoUnspentPoints, "배분할 스탯 포인트가 모자라다")
        }
        UnitAllocateError::StatCapped => Rejection::new(
            ErrorCode::InvalidAction,
            "이 스탯은 희귀도 상한에 닿았다: 포인트는 다른 스탯에 쓰거나 레벨이 올라 상한이 열린 뒤에 쓴다",
        ),
    }
}

fn parse_stat(raw: Option<&str>) -> Result<StatId, Rejection> {
    raw.and_then(|raw| serde_json::from_value(Value::String(raw.to_owned())).ok())
        .ok_or_else(|| {
            Rejection::new(
                ErrorCode::TargetNotFound,
                "choice_id(스탯 ID: str·vit·agi·int)가 필요하다",
            )
        })
}
