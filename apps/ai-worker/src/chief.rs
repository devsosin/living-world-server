//! Chief AI 구동 (SRV-68, D-107·D-108): AI Chief 를 켠 세력만, 게임 6시간 주기가 새로 열렸거나 위기일 때,
//! 직전 호출로부터 실시간 하한(60초)이 지났을 때만 입력 요약을 만들어 AI 에게 묻고 `Command::Proposal` 로 제출한다.
//! 호출이 없거나 실패해도 아무것도 제출하지 않는다: 그 틱은 엔진이 같은 틱에 규칙 정책으로 정한다.
//! 입력은 저장된 월드 문서에서 만든다: 자기 세력 자원과 다른 세력의 **공개 정보**(외교·대략의 규모)만 담는다.

use std::collections::BTreeMap;

use living_world_ai_client::{AiGateway, Fallback, chief_brief, chief_request};
use living_world_domain::event::WorldEvent as Incident;
use living_world_domain::faction::{Diplomacy, Faction};
use living_world_domain::ids::FactionId;
use living_world_domain::map::Region;
use living_world_domain::territory::Territory;
use living_world_domain::world::static_world;
use living_world_protocol::AiLayer;
use living_world_rules::chief::{RISK_HIGH, chief_inputs};
use living_world_storage::{CommandQueue, DocRecord, PersistedWorld, WorldStorage};
use serde::de::DeserializeOwned;

use crate::submit::{ProposalJob, SubmitError, propose_and_submit};

/// 세력 틱 주기 (게임 초, 엔진의 `TICK_SECONDS` 와 같다: 6시간).
const PERIOD_SECONDS: u64 = 6 * 3600;

/// 세력마다 마지막으로 물어본 게임 주기와 돌려 가며 묻는 순서.
#[derive(Debug, Default)]
pub struct ChiefMemory {
    periods: BTreeMap<String, u64>,
    next: usize,
}

/// 한 번의 확인 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChiefPass {
    /// 제출한 제안 수.
    pub submitted: usize,
    /// 폴백(정책으로 진행)으로 끝난 수. AI 가 꺼져 있으면 부르지 않으므로 세지 않는다.
    pub fell_back: usize,
}

/// 저장된 월드 문서에서 읽은 Chief 입력 재료.
struct View {
    factions: Vec<Faction>,
    territories: Vec<Territory>,
    incidents: Vec<Incident>,
    regions: Vec<Region>,
}

impl View {
    fn read(saved: &PersistedWorld) -> Option<View> {
        Some(View {
            factions: docs(&saved.factions)?,
            territories: docs(&saved.territories)?,
            incidents: docs(&saved.incidents)?,
            regions: static_world().ok()?.map.regions,
        })
    }

    fn inputs(&self, faction: &FactionId) -> (u8, bool) {
        chief_inputs(&self.territories, &self.incidents, &self.regions, faction)
    }
}

fn docs<T: DeserializeOwned>(records: &[DocRecord]) -> Option<Vec<T>> {
    records
        .iter()
        .map(|record| serde_json::from_value(record.doc.clone()).ok())
        .collect()
}

/// 켠 세력들에 대해 필요하면 제안을 요청해 제출한다. 한 번에 한 세력만 묻는다(계층 하한 60초).
///
/// # Errors
/// 월드를 읽지 못했거나 큐에 넣지 못했을 때.
pub async fn propose_chiefs(
    gateway: &AiGateway,
    storage: &dyn WorldStorage,
    queue: &dyn CommandQueue,
    world_id: &str,
    enabled: &[String],
    memory: &mut ChiefMemory,
    now_ms: u64,
) -> Result<ChiefPass, SubmitError> {
    let mut pass = ChiefPass::default();
    if enabled.is_empty() || !gateway.is_due(AiLayer::Chief, now_ms) {
        return Ok(pass);
    }
    let Some(saved) = storage.load(world_id).await? else {
        return Ok(pass);
    };
    let Some(view) = View::read(&saved) else {
        tracing::warn!("Chief 입력을 만들 월드 문서를 읽지 못했다 (정책으로 진행한다)");
        return Ok(pass);
    };
    let period = saved.game_time / PERIOD_SECONDS;
    for offset in 0..enabled.len() {
        let id = &enabled[(memory.next + offset) % enabled.len()];
        let Some(faction) = view.factions.iter().find(|f| &f.id.0 == id) else {
            continue;
        };
        let (risk, trade_blocked) = view.inputs(&faction.id);
        let crisis = risk >= RISK_HIGH || at_war(faction);
        if memory.periods.get(id) == Some(&period) && !crisis {
            continue;
        }
        let brief = chief_brief(faction, &view.factions, risk, trade_blocked);
        let job = ProposalJob {
            world_id: world_id.to_owned(),
            layer: AiLayer::Chief,
            proposer: id.clone(),
            based_on_version: saved.state_version,
        };
        match propose_and_submit(gateway, queue, &job, chief_request(&brief), now_ms).await {
            Ok(_) => pass.submitted += 1,
            Err(SubmitError::Fallback(Fallback::Disabled)) => break,
            Err(SubmitError::Fallback(_)) => pass.fell_back += 1,
            Err(error) => return Err(error),
        }
        memory.periods.insert(id.clone(), period);
        memory.next = (memory.next + offset + 1) % enabled.len();
        // 계층 하한(60초) 때문에 이번 확인에서는 한 세력만 묻는다.
        break;
    }
    Ok(pass)
}

fn at_war(faction: &Faction) -> bool {
    faction
        .diplomacy
        .iter()
        .any(|entry| entry.state == Diplomacy::War)
}

#[cfg(test)]
mod tests;
