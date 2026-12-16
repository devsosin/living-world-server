//! 세력 틱 (게임 6시간마다): 경제 → Chief 결정(제안 → 검증 → 확정) → 사건 정산·후속 → 새 사건 → 정리.
//! 시각은 예약 만기(`due`)를 쓴다: 따라잡기로 한꺼번에 처리해도 실시간으로 처리한 것과 같은 결과다.

use living_world_domain::ids::FactionId;
use living_world_domain::time::GameTime;
use living_world_protocol::{AiLayer, DecisionSource, ProposalDecided, StateVersion};
use living_world_rules::chief::{ActionEffect, ChiefAction, SupplyKind};

use super::constants::TICK_HOURS;
use super::decision::{commit, policy};
use super::economy;
use super::lifecycle::{assist, prune, settle_all, spawn};
use super::news;
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;

const SECONDS_PER_HOUR: u64 = 3600;

/// 틱 주기 (게임 초).
pub const TICK_SECONDS: u64 = TICK_HOURS * SECONDS_PER_HOUR;

/// 세력 틱 한 번을 처리하고 다음 틱을 예약한다. 세력 상태가 바뀌므로 `state_version` 이 한 번 오른다.
pub(in crate::world) fn run(state: &mut WorldState, due: GameTime) {
    state
        .jobs
        .schedule(GameTime(due.0 + TICK_SECONDS), JobKind::FactionTick);
    economy::run(&mut state.politics);
    chief_round(state, due);
    settle_all(state, due);
    spawn(state, due);
    prune(&mut state.politics);
    state.state_version = StateVersion(state.state_version.0 + 1);
}

/// 세력마다(정해진 순서) 행동을 확정한다. AI Chief 를 켠 세력은 검증을 통과해 기다리던 AI 계획을 먼저 쓰고(같은 `commit`
/// 으로 다시 검증), 계획이 없거나 확정에 실패하면 **같은 틱에** 정책이 정한다 (D-107: AI 가 없어도 게임은 멈추지 않는다).
fn chief_round(state: &mut WorldState, now: GameTime) {
    let ids: Vec<FactionId> = state
        .politics
        .factions
        .iter()
        .map(|f| f.id.clone())
        .collect();
    for id in ids {
        let from_ai = ai_plan(state, &id);
        if let Some((action, effect)) = from_ai {
            announce(state, &id, &action, effect.food_gain, now);
            continue;
        }
        let Some(decision) = policy(&mut state.politics, &state.map.regions, &id) else {
            continue;
        };
        match commit(
            &mut state.politics,
            &state.map.regions,
            &id,
            &decision.action,
        ) {
            Ok(effect) => announce(state, &id, &decision.action, effect.food_gain, now),
            Err(error) => tracing::warn!(faction = %id.0, %error, "Chief 결정을 확정하지 못했다"),
        }
    }
}

/// AI Chief 를 켠 세력의 계획을 확정해 본다. 확정하면 `(행동, 효과)`, 계획이 없거나 거부되면 `None`(정책으로 넘어간다).
/// 켠 세력이 정책으로 돌아갈 때는 기록(`source: policy`)과 폴백 계측을 남긴다.
fn ai_plan(state: &mut WorldState, id: &FactionId) -> Option<(ChiefAction, ActionEffect)> {
    if !state.politics.is_ai_chief(id) {
        return None;
    }
    let reason = match state.politics.take_plan(id) {
        None => "no_plan".to_owned(),
        Some(action) => match commit(&mut state.politics, &state.map.regions, id, &action) {
            Ok(effect) => return Some((action, effect)),
            Err(error) => {
                tracing::warn!(faction = %id.0, %error, "AI Chief 계획을 확정하지 못했다: 정책으로 진행한다");
                "commit_rejected".to_owned()
            }
        },
    };
    state.ai.record_fallback(AiLayer::Chief);
    state.proposals.push(ProposalDecided {
        layer: AiLayer::Chief,
        proposer: id.0.clone(),
        accepted: false,
        reject_reason: Some(reason),
        source: DecisionSource::Policy,
    });
    None
}

/// 확정한 행동을 소식으로 알리고, 식량 보급이면 사건에 보탠다.
fn announce(
    state: &mut WorldState,
    id: &FactionId,
    action: &ChiefAction,
    food_gain: u32,
    now: GameTime,
) {
    news::announce(state, id, action);
    if matches!(
        action,
        ChiefAction::Supply {
            kind: SupplyKind::Food
        }
    ) {
        assist(state, id, food_gain, now);
    }
}
