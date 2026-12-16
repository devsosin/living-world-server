//! 제안 검증: 버전 → 중복 → 규칙(`rules::chief::validate`·`rules::events::can_start`). 상태는 바꾸지 않는다.

use living_world_domain::event::{SPAWNABLE_TEMPLATES, WorldEvent, template};
use living_world_domain::faction::Faction;
use living_world_domain::ids::FactionId;
use living_world_domain::map::Region;
use living_world_domain::territory::Territory;
use living_world_domain::time::GameTime;
use living_world_protocol::{
    DecisionSource, ProposalBody, ProposalDecided, ProposalEnvelope, RejectReason,
};
use living_world_rules::chief::{
    ActionEffect, ChiefAction, ChiefError, ChiefWorld, validate as chief_validate,
};
use living_world_rules::events::{EventPlan, SpawnContext, can_start};

use super::seen::SeenProposals;

/// 검증이 보는 월드 요약 (엔진이 지금 상태에서 채운다).
#[derive(Debug, Clone, Copy)]
pub struct ValidationContext<'a> {
    /// 지금 월드 상태 버전.
    pub state_version: u64,
    /// 제안이 이 버전 수보다 더 낡으면 거부한다.
    pub max_stale_versions: u64,
    pub now: GameTime,
    pub factions: &'a [Faction],
    pub territories: &'a [Territory],
    pub regions: &'a [Region],
    pub events: &'a [WorldEvent],
    /// Chief 제안자 세력 영토 주변 위험도 (0~100).
    pub risk: u8,
    pub trade_blocked: bool,
}

/// 규칙까지 통과한 제안. 확정 여부와 반영은 엔진이 정한다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accepted {
    Chief {
        faction: FactionId,
        action: ChiefAction,
        effect: ActionEffect,
    },
    World(EventPlan),
}

/// 제안 하나를 검증한다. 같은 입력이면 같은 결과다.
///
/// # Errors
/// 거부 사유 (`RejectReason`). 거부해도 제안 ID 는 평가한 것으로 남는다.
pub fn validate(
    envelope: &ProposalEnvelope,
    ctx: &ValidationContext<'_>,
    seen: &mut SeenProposals,
) -> Result<Accepted, RejectReason> {
    if !seen.first_time(&envelope.proposal_id) {
        return Err(RejectReason::Duplicate);
    }
    let behind = ctx.state_version.checked_sub(envelope.based_on_version);
    if behind.is_none_or(|behind| behind > ctx.max_stale_versions) {
        return Err(RejectReason::StaleVersion);
    }
    match &envelope.body {
        ProposalBody::Chief { action } => chief(envelope, action, ctx),
        ProposalBody::World {
            template_id,
            region_id,
            factions,
        } => world(template_id, region_id, factions, ctx),
    }
}

/// 검증 결과를 서버 전용 기록으로 만든다. 채택은 `source: ai`, 거부는 사유 코드가 붙는다.
pub fn decided(
    envelope: &ProposalEnvelope,
    result: &Result<Accepted, RejectReason>,
) -> ProposalDecided {
    ProposalDecided {
        layer: envelope.layer,
        proposer: envelope.proposer.clone(),
        accepted: result.is_ok(),
        reject_reason: result.as_ref().err().map(|reason| reason.code().to_owned()),
        source: DecisionSource::Ai,
    }
}

fn chief(
    envelope: &ProposalEnvelope,
    action: &ChiefAction,
    ctx: &ValidationContext<'_>,
) -> Result<Accepted, RejectReason> {
    let faction = ctx
        .factions
        .iter()
        .find(|known| known.id.0 == envelope.proposer)
        .ok_or(RejectReason::UnknownProposer)?;
    let world = ChiefWorld {
        factions: ctx.factions,
        territories: ctx.territories,
        risk: ctx.risk,
        trade_blocked: ctx.trade_blocked,
    };
    let effect = chief_validate(faction, action, &world).map_err(|error| match error {
        ChiefError::UnknownTarget(_) => RejectReason::UnknownFaction,
        _ => RejectReason::ChiefRule,
    })?;
    Ok(Accepted::Chief {
        faction: faction.id.clone(),
        action: action.clone(),
        effect,
    })
}

fn world(
    template_id: &str,
    region_id: &str,
    factions: &[String],
    ctx: &ValidationContext<'_>,
) -> Result<Accepted, RejectReason> {
    // 새 사건 유형은 만들 수 없다: 서버가 시작 가능으로 정한 템플릿만.
    let template = SPAWNABLE_TEMPLATES
        .iter()
        .find(|id| **id == template_id)
        .and_then(|id| template(id))
        .ok_or(RejectReason::UnknownTemplate)?;
    let region = ctx
        .regions
        .iter()
        .find(|known| known.id.0 == region_id)
        .map(|known| known.id.clone())
        .ok_or(RejectReason::UnknownRegion)?;
    let factions = factions
        .iter()
        .map(|id| {
            ctx.factions
                .iter()
                .find(|known| known.id.0 == *id)
                .map(|known| known.id.clone())
                .ok_or(RejectReason::UnknownFaction)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let spawn = SpawnContext {
        now: ctx.now,
        regions: ctx.regions,
        territories: ctx.territories,
        factions: ctx.factions,
        events: ctx.events,
    };
    can_start(&spawn, &[], template, &region).map_err(|_| RejectReason::EventRule)?;
    Ok(Accepted::World(EventPlan {
        template,
        region,
        factions,
    }))
}
