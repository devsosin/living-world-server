//! 정착지 주점 (design/24, D-088·D-089): `recruit_mercenary`·`dismiss_unit`, 스냅샷 `tavern`.
//! 모집·해고는 이벤트 하나가 부대·금화 변경을 함께 확정한다 (이동 변경 경로를 거치지 않는다, `shop` 과 같다).
//! 같은 요청의 재전송은 `act` 의 멱등 키가 막는다.

use living_world_domain::EntityId;
use living_world_domain::stats::derive;
use living_world_domain::time::Position;
use living_world_domain::unit::{MercenaryPreset, Tavern, UnitKind};
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, CandidateId, ErrorCode, EventBody,
    JobSummary, MercenaryCandidate, RecruitBlock, TavernId, TavernView, UnitView,
};
use living_world_rules::army::{
    ArmyCommandError, Hire, HireQuote, check_recruit, dismiss, quote_hire, recruit,
};

use super::change::Rejection;
use super::emit::emit;
use super::{formation, narration, recovery, view};
use crate::clock::ClockReading;
use crate::world::types::WorldState;

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    matches!(action, ActionId::RecruitMercenary | ActionId::DismissUnit)
}

/// 행동 하나를 확정하고 응답을 만든다. 거절이면 상태는 그대로다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<ActionAccepted, Rejection> {
    // 부대를 바꾸기 전에 회복분을 확정한다 (새 유닛이 지난 시간만큼 공짜로 회복하지 않게).
    recovery::commit(state, now.game_time);
    match request.action_id {
        ActionId::RecruitMercenary => recruit_mercenary(state, now, request)?,
        _ => dismiss_unit(state, request)?,
    }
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

fn recruit_mercenary(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<(), Rejection> {
    let tavern = tavern_here(state)
        .cloned()
        .ok_or_else(|| Rejection::new(ErrorCode::NotAtTavern, "주점이 있는 정착지에 있지 않다"))?;
    let (slot, candidate) = request
        .target_id
        .as_deref()
        .and_then(|id| {
            tavern
                .candidates
                .iter()
                .enumerate()
                .find(|(_, preset)| preset.id == id)
        })
        .ok_or_else(|| {
            Rejection::new(
                ErrorCode::TargetNotFound,
                "target_id(주점 후보 ID)가 이 주점에 없다",
            )
        })?;
    let unit_id = EntityId(state.last_entity + 1);
    let hired = recruit(
        &state.army,
        state.character.level,
        state.character.gold,
        candidate,
        &state.catalog.unit_jobs,
        Hire {
            unit_id,
            hired_at: now.game_time.0,
            world_seed: state.world_seed,
            slot,
        },
    )
    .map_err(|error| Rejection::new(ErrorCode::from(&error), error.to_string()))?;
    let fee = state.character.gold - hired.gold;
    state.army = hired.army;
    state.character.gold = hired.gold;
    state.last_entity += 1;
    formation::prune(state);
    let text = narration::unit_recruited(&hired.unit.name, fee);
    emit(
        state,
        text,
        EventBody::UnitRecruited {
            unit: UnitView::from(&hired.unit),
            signing_fee: fee,
        },
    );
    Ok(())
}

fn dismiss_unit(state: &mut WorldState, request: &ActionRequest) -> Result<(), Rejection> {
    if state.character.dungeon_run.is_some() {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "던전 안에서는 해고할 수 없다",
        ));
    }
    let id = request
        .target_id
        .as_deref()
        .and_then(|raw| raw.parse::<u64>().ok())
        .map(EntityId)
        .ok_or_else(|| {
            Rejection::new(
                ErrorCode::InvalidAction,
                "target_id(용병 유닛 ID)가 필요하다 (숫자 ID)",
            )
        })?;
    let (army, unit) = dismiss(&state.army, id).map_err(|error| rejection(&error))?;
    state.army = army;
    formation::prune(state);
    let text = narration::unit_dismissed(&unit.name);
    emit(state, text, EventBody::UnitDismissed { unit_id: unit.id });
    Ok(())
}

fn rejection(error: &ArmyCommandError) -> Rejection {
    Rejection::new(ErrorCode::from(error), error.to_string())
}

/// 지금 서 있는 정착지의 주점: 정지해 있을 때만 있다.
fn tavern_here(state: &WorldState) -> Option<&Tavern> {
    if state.travel.is_some() || state.character.dungeon_run.is_some() {
        return None;
    }
    let Position::AtNode { location } = &state.character.position else {
        return None;
    };
    state
        .catalog
        .taverns
        .iter()
        .find(|tavern| &tavern.location == location)
}

/// 이 후보를 지금 고용할 때의 견적: 다음 유닛 ID 로 희귀도·가격이 정해진다 (고용과 같은 함수, 천장 없음).
fn quote<'a>(state: &'a WorldState, preset: &MercenaryPreset, slot: usize) -> HireQuote<'a> {
    let hire = Hire {
        unit_id: EntityId(state.last_entity + 1),
        hired_at: 0,
        world_seed: state.world_seed,
        slot,
    };
    quote_hire(preset, &state.catalog.unit_jobs, hire)
}

/// 후보를 지금 모집할 수 없는 이유 (행동 거절과 같은 판정 함수, 희귀도 배율을 곱한 계약금).
fn blocked(state: &WorldState, preset: &MercenaryPreset, slot: usize) -> Option<RecruitBlock> {
    let fee = quote(state, preset, slot).signing_fee;
    check_recruit(
        &state.army,
        state.character.level,
        state.character.gold,
        preset,
        fee,
    )
    .err()
    .map(|error| RecruitBlock::from(&error))
}

/// 스냅샷 `tavern`: 주점이 있는 정착지에 정지해 있을 때만.
pub(super) fn view(state: &WorldState) -> Option<TavernView> {
    let tavern = tavern_here(state)?;
    Some(TavernView {
        tavern_id: TavernId::new(tavern.id.clone()),
        candidates: tavern
            .candidates
            .iter()
            .enumerate()
            .map(|(slot, preset)| candidate_view(state, preset, slot))
            .collect(),
    })
}

/// 후보 한 칸의 화면: 직업이 있으면 희귀도·직업·배율 적용 가격·1레벨 스탯이 함께 나온다.
fn candidate_view(state: &WorldState, preset: &MercenaryPreset, slot: usize) -> MercenaryCandidate {
    let quote = quote(state, preset, slot);
    let scaled = quote.rarity.is_some();
    MercenaryCandidate {
        id: CandidateId::new(preset.id.clone()),
        name: preset.name.clone(),
        stats: preset.stats,
        wage: quote.wage,
        signing_fee: quote.signing_fee,
        required_level: preset.required_level,
        blocked: blocked(state, preset, slot),
        rarity: quote.rarity,
        job: quote.job.map(JobSummary::from),
        base_signing_fee: scaled.then_some(preset.signing_fee),
        base_wage: scaled.then_some(preset.wage),
        base_stats: quote.job.map(|job| job.base),
        initial_stats: quote.job.map(|job| derive(job.base, None)),
    }
}

/// 지금 요청할 수 있는 행동: 모집할 수 있는 후보가 있으면 `recruit_mercenary`, 용병이 있으면 `dismiss_unit`.
pub(super) fn available(state: &WorldState) -> Vec<ActionId> {
    let mut ids = Vec::new();
    if tavern_here(state).is_some_and(|tavern| {
        tavern
            .candidates
            .iter()
            .enumerate()
            .any(|(slot, preset)| blocked(state, preset, slot).is_none())
    }) {
        ids.push(ActionId::RecruitMercenary);
    }
    if state
        .army
        .units()
        .iter()
        .any(|unit| unit.kind == UnitKind::Mercenary)
    {
        ids.push(ActionId::DismissUnit);
    }
    ids
}
