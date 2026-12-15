//! 수동 급식 `feed_unit` (design/26, D-043 C): 식량 1 을 써서 포획 몬스터의 유대감을 +3 올린다.
//! 유닛당 게임 하루(자정 기준) 한 번이고, 일일 정산의 식량 소모와는 별개다. 상태 변경은 `bond_changed`
//! 이벤트 하나가 확정하므로 이동 변경 경로(`Change`)를 거치지 않는다 (`bag` 과 같다).

use living_world_domain::EntityId;
use living_world_domain::time::GameTime;
use living_world_domain::unit::{Unit, UnitKind, UnitStatus};
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, BondReason, ErrorCode, EventBody,
};
use living_world_rules::bond::{BondEvent, apply_bond_event};

use super::change::Rejection;
use super::emit::emit;
use super::upkeep::SECONDS_PER_DAY;
use super::view;
use crate::clock::ClockReading;
use crate::world::types::WorldState;

/// 급식 한 번에 드는 식량.
const FEED_FOOD_COST: u32 = 1;

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    action == ActionId::FeedUnit
}

/// 지금 급식을 줄 수 있는 포획 몬스터가 있는가 (`available_actions` 후보).
pub(super) fn available(state: &WorldState, now: GameTime) -> bool {
    state.character.food >= FEED_FOOD_COST
        && state
            .army
            .units()
            .iter()
            .any(|unit| feedable(unit, now).is_ok())
}

/// 이 유닛에게 지금 급식할 수 있는가 (스냅샷 `can_feed`): 식량이 있고 포획 몬스터가 준비 상태이며 오늘 아직 안 먹였다.
pub(super) fn can_feed(state: &WorldState, unit: &Unit, now: GameTime) -> bool {
    state.character.food >= FEED_FOOD_COST && feedable(unit, now).is_ok()
}

/// 급식을 확정하고 응답을 만든다. 거절이면 상태는 그대로다.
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
        .ok_or_else(|| {
            Rejection::new(
                ErrorCode::InvalidAction,
                "target_id(부대 포획 몬스터, 숫자 ID)가 필요하다",
            )
        })?;
    if state.pending.get(id).is_some() {
        return Err(invalid("보류 중인 개체에게는 급식할 수 없다"));
    }
    let unit = state
        .army
        .get(id)
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "부대에 그런 유닛이 없다"))?;
    feedable(unit, now.game_time).map_err(invalid)?;
    if state.character.food < FEED_FOOD_COST {
        return Err(invalid("식량이 모자란다 (식량 1 이 필요하다)"));
    }
    let unit = state
        .army
        .get_mut(id)
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "부대에 그런 유닛이 없다"))?;
    unit.growth.fed_day = Some(day(now.game_time));
    let name = unit.name.clone();
    let change = apply_bond_event(unit, BondEvent::FeedAction)
        .ok_or_else(|| invalid("포획 몬스터에게만 급식할 수 있다"))?;
    state.character.food -= FEED_FOOD_COST;
    emit(
        state,
        format!("{name}에게 먹이를 주었다. 유대감 {}", change.bond),
        EventBody::BondChanged {
            unit_id: id,
            delta: change.delta,
            bond: change.bond,
            reason: BondReason::FeedAction,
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

/// 이 유닛이 오늘 급식을 받을 수 있는가. 못 받으면 거절 사유.
fn feedable(unit: &Unit, now: GameTime) -> Result<(), &'static str> {
    if !matches!(unit.kind, UnitKind::CapturedMonster { .. }) {
        return Err("포획 몬스터에게만 급식할 수 있다");
    }
    if unit.status != UnitStatus::Ready {
        return Err("부상 중인 유닛에게는 급식할 수 없다");
    }
    if unit.growth.fed_day == Some(day(now)) {
        return Err("오늘 이미 급식했다 (급식 완료)");
    }
    Ok(())
}

fn day(now: GameTime) -> u64 {
    now.0 / SECONDS_PER_DAY
}

fn invalid(message: &str) -> Rejection {
    Rejection::new(ErrorCode::InvalidAction, message)
}
