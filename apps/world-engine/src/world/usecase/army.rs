//! 부대 관리 행동: 보류 개체 편입(`enlist_unit`)·방생(`release_unit`)·교체(`replace_unit`)와 전술 프리셋
//! (`set_tactic`). 규칙(`rules::army`)이 판정하고, 여기서는 적용할 변경과 이벤트만 만든다.

use living_world_domain::EntityId;
use living_world_domain::unit::{Army, PendingTamed, Tactic};
use living_world_protocol::{ActionRequest, ErrorCode, EventBody, StateChangeCause};
use living_world_rules::army::{
    ArmyCommandError, enlist_pending, release, release_pending, replace_with_pending,
};
use serde_json::Value;

use super::change::{Change, Rejection, Roster};
use super::narration;
use crate::world::types::WorldState;

impl From<&ArmyCommandError> for Rejection {
    fn from(error: &ArmyCommandError) -> Rejection {
        let mut message = error.to_string();
        if let ArmyCommandError::Full { candidates, .. } = error {
            let list: Vec<String> = candidates
                .iter()
                .map(|c| format!("{}(id {}, HP {}/{})", c.name, c.id.0, c.hp, c.max_hp))
                .collect();
            message = format!("{message}. 교체 후보: {}", list.join(", "));
        }
        Rejection::new(ErrorCode::from(error), message)
    }
}

/// `enlist_unit`: 보류 개체를 부대에 편입한다. 가득 차면 `SQUAD_FULL` 과 교체 후보를 돌려준다.
pub(super) fn enlist(state: &WorldState, request: &ActionRequest) -> Result<Change, Rejection> {
    let id = entity(request.target_id.as_deref(), "target_id(보류 개체)")?;
    let (army, pending) =
        enlist_pending(&state.army, &state.pending, id).map_err(|error| Rejection::from(&error))?;
    let unit = army
        .get(id)
        .cloned()
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "편입한 개체를 찾지 못했다"))?;
    let text = narration::unit_enlisted(&unit.name, army.used_slots(), army.capacity());
    Ok(roster_change(
        state,
        text,
        EventBody::UnitEnlisted { unit },
        army,
        pending,
    ))
}

/// `release_unit`: 부대 유닛 또는 보류 개체를 방생한다.
pub(super) fn release_unit(
    state: &WorldState,
    request: &ActionRequest,
) -> Result<Change, Rejection> {
    let id = entity(request.target_id.as_deref(), "target_id(유닛)")?;
    let (army, pending, released) = if state.army.contains(id) {
        let (army, unit) = release(&state.army, id).map_err(|error| Rejection::from(&error))?;
        (army, state.pending.clone(), unit)
    } else {
        let (pending, unit) =
            release_pending(&state.pending, id).map_err(|error| Rejection::from(&error))?;
        (state.army.clone(), pending, unit)
    };
    let text = narration::unit_released(&released.name);
    let body = released_body(released.id);
    Ok(roster_change(state, text, body, army, pending))
}

/// `replace_unit`: 부대 유닛을 방생하고 보류 개체를 그 자리에 편입한다.
pub(super) fn replace_unit(
    state: &WorldState,
    request: &ActionRequest,
) -> Result<Change, Rejection> {
    let pending_id = entity(request.target_id.as_deref(), "target_id(보류 개체)")?;
    let release_id = entity(
        request.replace_target_id.as_deref(),
        "replace_target_id(방생할 부대 유닛)",
    )?;
    let (army, pending, released) =
        replace_with_pending(&state.army, &state.pending, pending_id, release_id)
            .map_err(|error| Rejection::from(&error))?;
    let enlisted = army
        .get(pending_id)
        .cloned()
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "편입한 개체를 찾지 못했다"))?;
    let enlisted_text =
        narration::unit_enlisted(&enlisted.name, army.used_slots(), army.capacity());
    let mut change = roster_change(
        state,
        narration::unit_released(&released.name),
        released_body(released.id),
        army,
        pending,
    );
    change
        .after
        .push((enlisted_text, EventBody::UnitEnlisted { unit: enlisted }));
    Ok(change)
}

/// `set_tactic`: 부대 전술 프리셋을 정한다 (다음 전투부터 적용).
pub(super) fn set_tactic(state: &WorldState, request: &ActionRequest) -> Result<Change, Rejection> {
    let raw = request
        .target_id
        .as_deref()
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "target_id(전술)가 필요하다"))?;
    let tactic: Tactic = serde_json::from_value(Value::String(raw.to_owned())).map_err(|_| {
        Rejection::new(
            ErrorCode::InvalidAction,
            "전술은 attack, balanced, retreat 중 하나다",
        )
    })?;
    let text = narration::tactic_set(tactic_label(tactic));
    let mut change = Change::instant(
        state.character.position.clone(),
        text,
        EventBody::StateChanged {
            cause: StateChangeCause::TacticSet { tactic },
        },
    );
    change.tactic = Some(tactic);
    Ok(change)
}

fn tactic_label(tactic: Tactic) -> &'static str {
    match tactic {
        Tactic::Attack => "공격",
        Tactic::Balanced => "균형",
        Tactic::Retreat => "후퇴",
    }
}

fn released_body(unit_id: EntityId) -> EventBody {
    EventBody::StateChanged {
        cause: StateChangeCause::UnitReleased { unit_id },
    }
}

fn roster_change(
    state: &WorldState,
    text: String,
    body: EventBody,
    army: Army,
    pending: PendingTamed,
) -> Change {
    let mut change = Change::instant(state.character.position.clone(), text, body);
    change.roster = Some(Roster { army, pending });
    change
}

/// 개체 ID 문자열 → `EntityId`.
fn entity(raw: Option<&str>, label: &str) -> Result<EntityId, Rejection> {
    raw.and_then(|value| value.parse::<u64>().ok())
        .map(EntityId)
        .ok_or_else(|| {
            Rejection::new(
                ErrorCode::InvalidAction,
                format!("{label} 가 필요하다 (숫자 ID)"),
            )
        })
}
