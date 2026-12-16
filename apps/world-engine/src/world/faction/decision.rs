//! Chief 결정: 정책(`rules::chief::decide`) 또는 외부 제안(PHASE 2 AI)이 낸 행동을 같은 길로 검증하고 확정한다.
//! 제안 → 검증(`rules::chief::validate`) → 자원·외교 반영. 검증에 실패한 제안은 아무것도 바꾸지 않는다.

use living_world_domain::event::{EventState, template};
use living_world_domain::faction::FactionError;
use living_world_domain::ids::FactionId;
use living_world_domain::map::Region;
use living_world_rules::chief::{
    ActionEffect, ChiefAction, ChiefDecision, ChiefError, ChiefWorld, decide, validate,
};
use thiserror::Error;

use super::constants::{RISK_PER_DANGER, RISK_PER_EVENT_BONUS};
use super::state::Politics;

/// 제안을 확정하지 못한 이유.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CommitError {
    #[error("알 수 없는 세력: {0}")]
    UnknownFaction(String),
    #[error("제안을 검증하지 못했다: {0}")]
    Rejected(#[from] ChiefError),
    #[error("자원을 반영하지 못했다: {0}")]
    Resource(#[from] FactionError),
}

/// 정책이 고른 결정. 같은 시드·상태면 같은 결정이다.
pub(super) fn policy(
    politics: &mut Politics,
    regions: &[Region],
    faction: &FactionId,
) -> Option<ChiefDecision> {
    let own = politics.faction(faction)?.clone();
    let (risk, trade_blocked) = inputs(politics, regions, faction);
    let world = ChiefWorld {
        factions: &politics.factions,
        territories: &politics.territories,
        risk,
        trade_blocked,
    };
    Some(decide(&own, &world, &mut politics.rng))
}

/// 행동 하나를 검증하고 확정한다 (정책 결정도, 외부 제안도 이 함수 하나를 거친다).
///
/// # Errors
/// 모르는 세력, 검증 실패, 자원 반영 실패. 실패하면 상태는 그대로다.
pub fn commit(
    politics: &mut Politics,
    regions: &[Region],
    faction: &FactionId,
    action: &ChiefAction,
) -> Result<ActionEffect, CommitError> {
    let own = politics
        .faction(faction)
        .ok_or_else(|| CommitError::UnknownFaction(faction.0.clone()))?
        .clone();
    let (risk, trade_blocked) = inputs(politics, regions, faction);
    let effect = validate(
        &own,
        action,
        &ChiefWorld {
            factions: &politics.factions,
            territories: &politics.territories,
            risk,
            trade_blocked,
        },
    )?;
    // 반영은 복사본에 먼저 해 보고(자원 오류가 나면 원본은 그대로) 성공하면 되돌려 쓴다.
    let mut next = own;
    next.resources.spend_food(effect.food_cost)?;
    next.resources.lose_troops(effect.troops_cost)?;
    next.resources.add_food(effect.food_gain);
    next.recruit(effect.troops_gain);
    if let Some(slot) = politics.faction_mut(faction) {
        slot.resources = next.resources;
    }
    if let Some(change) = &effect.diplomacy {
        politics.set_diplomacy(faction, &change.with, change.to);
    }
    Ok(effect)
}

/// Chief 가 보는 위험도(0~100)와 교역로 차단 여부: 통제하는 영토의 지역 위험도와 진행 중 사건의 가산에서 계산한다.
pub(in crate::world) fn inputs(
    politics: &Politics,
    regions: &[Region],
    faction: &FactionId,
) -> (u8, bool) {
    let mut risk = 0u8;
    let mut blocked = false;
    for territory in politics
        .territories
        .iter()
        .filter(|t| &t.controller == faction)
    {
        let danger = regions
            .iter()
            .find(|r| r.id == territory.region)
            .map_or(0, |r| r.danger);
        let mut bonus = 0u8;
        for event in politics
            .events
            .iter()
            .filter(|e| e.state == EventState::Active && e.region == territory.region)
        {
            if let Some(t) = template(&event.template.0) {
                bonus = bonus.saturating_add(t.risk_bonus);
                blocked |= t.trade_restricted;
            }
        }
        let here = danger
            .saturating_mul(RISK_PER_DANGER)
            .saturating_add(bonus.saturating_mul(RISK_PER_EVENT_BONUS));
        risk = risk.max(here.min(100));
    }
    (risk, blocked)
}
