//! World AI 구동 (SRV-69, D-107·D-108): 게임 하루가 바뀌었거나 사건이 새로 끝났을 때, 직전 호출로부터 실시간 하한(300초)이
//! 지났을 때만 입력 요약을 만들어 AI 에게 사건 후보를 묻고 `Command::Proposal` 로 제출한다.
//! 입력은 서버가 규칙(`can_start`)으로 미리 거른 (템플릿, 지역) 선택지뿐이라 AI 는 기존 템플릿 안에서 고르기만 한다.
//! 고를 것이 없거나 AI 가 꺼져 있거나 실패하면 아무것도 제출하지 않고, 사건은 평소처럼 규칙 기반으로 시작된다.

use living_world_ai_client::{AiGateway, Fallback, world_brief, world_request};
use living_world_domain::event::WorldEvent as Incident;
use living_world_domain::faction::Faction;
use living_world_domain::territory::Territory;
use living_world_domain::time::GameTime;
use living_world_domain::world::static_world;
use living_world_protocol::AiLayer;
use living_world_rules::events::SpawnContext;
use living_world_storage::{CommandQueue, DocRecord, WorldStorage};
use serde::de::DeserializeOwned;

use crate::submit::{ProposalJob, SubmitError, propose_and_submit};

/// 제안자 이름 (World 는 세력이 아니다).
const WORLD_PROPOSER: &str = "world";

/// 게임 하루 (게임 초).
const DAY_SECONDS: u64 = 24 * 3600;

/// 마지막으로 물어본 게임 날짜와 그때 끝나 있던 사건 수.
#[derive(Debug, Default)]
pub struct WorldMemory {
    day: Option<u64>,
    closed: usize,
}

/// 한 번의 확인 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorldPass {
    pub submitted: usize,
    /// 폴백(규칙 기반 시작)으로 끝난 수. AI 가 꺼져 있으면 부르지 않으므로 세지 않는다.
    pub fell_back: usize,
}

/// 필요하면 사건 후보를 요청해 제출한다.
///
/// # Errors
/// 월드를 읽지 못했거나 큐에 넣지 못했을 때.
pub async fn propose_world(
    gateway: &AiGateway,
    storage: &dyn WorldStorage,
    queue: &dyn CommandQueue,
    world_id: &str,
    memory: &mut WorldMemory,
    now_ms: u64,
) -> Result<WorldPass, SubmitError> {
    let mut pass = WorldPass::default();
    if !gateway.is_due(AiLayer::World, now_ms) {
        return Ok(pass);
    }
    let Some(saved) = storage.load(world_id).await? else {
        return Ok(pass);
    };
    let (Some(factions), Some(territories), Some(incidents), Ok(fixed)) = (
        docs::<Faction>(&saved.factions),
        docs::<Territory>(&saved.territories),
        docs::<Incident>(&saved.incidents),
        static_world(),
    ) else {
        tracing::warn!("World 입력을 만들 월드 문서를 읽지 못했다 (규칙 기반 시작으로 진행한다)");
        return Ok(pass);
    };
    let day = saved.game_time / DAY_SECONDS;
    let closed = incidents
        .iter()
        .filter(|incident| incident.state.is_terminal())
        .count();
    if memory.day == Some(day) && memory.closed == closed {
        return Ok(pass);
    }
    let brief = world_brief(&SpawnContext {
        now: GameTime(saved.game_time),
        regions: &fixed.map.regions,
        territories: &territories,
        factions: &factions,
        events: &incidents,
    });
    if brief.options.is_empty() {
        // 시작할 수 있는 사건이 없다: 부르지 않고 이 날짜는 넘어간다.
        memory.day = Some(day);
        memory.closed = closed;
        return Ok(pass);
    }
    let job = ProposalJob {
        world_id: world_id.to_owned(),
        layer: AiLayer::World,
        proposer: WORLD_PROPOSER.to_owned(),
        based_on_version: saved.state_version,
    };
    match propose_and_submit(gateway, queue, &job, world_request(&brief), now_ms).await {
        Ok(_) => pass.submitted += 1,
        Err(SubmitError::Fallback(Fallback::Disabled)) => return Ok(pass),
        Err(SubmitError::Fallback(_)) => pass.fell_back += 1,
        Err(error) => return Err(error),
    }
    memory.day = Some(day);
    memory.closed = closed;
    Ok(pass)
}

fn docs<T: DeserializeOwned>(records: &[DocRecord]) -> Option<Vec<T>> {
    records
        .iter()
        .map(|record| serde_json::from_value(record.doc.clone()).ok())
        .collect()
}

#[cfg(test)]
mod tests;
