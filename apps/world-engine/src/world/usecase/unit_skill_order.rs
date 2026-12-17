//! 용병·병사의 전투 스킬 사용 순서 (design/34 H-3, D-159 A): `set_unit_skill_order`.
//! 서버가 그 유닛의 직업 라인·단계가 허용하는 스킬만 받아 유닛별로 저장하고, 전투 시작 때 입력으로 싣는다.
//! 전투 밖에서만 바꿀 수 있고(다음 전투부터 적용), 같은 요청의 재전송은 `act` 의 멱등 키가 첫 응답을 돌려준다.

use living_world_domain::EntityId;
use living_world_domain::unit::{SkillOrderError, Unit, UnitJobDef, unit_job};
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, ErrorCode, EventBody, StateChangeCause,
};
use living_world_rules::battle::Ability;

use super::change::Rejection;
use super::emit::emit;
use super::view;
use crate::clock::ClockReading;
use crate::world::types::WorldState;

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    action == ActionId::SetUnitSkillOrder
}

/// 순서를 정할 수 있는 유닛(직업이 있는 용병·병사)이 있는가.
pub(super) fn available(state: &WorldState) -> Option<ActionId> {
    state
        .army
        .units()
        .iter()
        .any(|unit| job_of(state, unit).is_some())
        .then_some(ActionId::SetUnitSkillOrder)
}

/// 유닛의 직업 행 (직업이 없는 유닛·포획 몬스터는 `None`).
pub(super) fn job_of<'a>(state: &'a WorldState, unit: &Unit) -> Option<&'a UnitJobDef> {
    unit.sheet
        .job
        .as_deref()
        .and_then(|id| unit_job(&state.catalog.unit_jobs, id))
}

/// 유닛이 전투에서 쓰는 순서 (저장된 순서, 없으면 라인 기본 순서). 직업이 없으면 비어 있다.
pub(super) fn order_of(state: &WorldState, unit: &Unit) -> Vec<String> {
    job_of(state, unit).map_or_else(Vec::new, |job| {
        unit.sheet
            .skill_order
            .clone()
            .unwrap_or_else(|| job.default_skill_order())
    })
}

/// 전투 입력: 유닛의 순서를 `Ability` 로 바꾼다. 카탈로그에 없는 ID 는 버린다.
pub(super) fn abilities(state: &WorldState, unit: &Unit) -> Vec<Ability> {
    order_of(state, unit)
        .iter()
        .filter_map(|id| Ability::parse_skill(id))
        .collect()
}

/// 순서를 저장하고 응답을 만든다. 거절이면 상태는 그대로다.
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
    let job = job_of(state, unit).ok_or_else(|| {
        Rejection::new(
            ErrorCode::InvalidAction,
            "직업이 있는 용병·병사만 스킬 순서를 정한다",
        )
    })?;
    if let Some(skills) = &request.skills {
        job.validate_skill_order(skills).map_err(rejection)?;
    }
    let stored = request.skills.clone();
    let saved = stored.clone().unwrap_or_else(|| job.default_skill_order());
    let text = format!("{}의 스킬 순서를 정했다.", unit.name);
    if let Some(unit) = state.army.get_mut(id) {
        unit.sheet.skill_order = stored;
    }
    emit(
        state,
        text,
        EventBody::StateChanged {
            cause: StateChangeCause::UnitSkillOrderSet {
                unit_id: id,
                skills: saved,
            },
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

fn rejection(error: SkillOrderError) -> Rejection {
    let message = match error {
        SkillOrderError::NotAllowed(id) => {
            format!("이 유닛의 직업이 쓸 수 없는 스킬이다: {id}")
        }
        SkillOrderError::Duplicate(id) => format!("같은 스킬이 두 번 들어 있다: {id}"),
        SkillOrderError::TooMany { slots } => format!("스킬 칸은 {slots}개까지다"),
    };
    Rejection::new(ErrorCode::InvalidAction, message)
}
