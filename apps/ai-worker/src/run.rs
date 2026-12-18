//! ai-worker 실행: AI 모드에 맞는 게이트웨이를 만들고 종료 신호까지 기다린다.
//! 연출 서술(SRV-71)·Chief 제안(SRV-68)·World 제안(SRV-69)을 여기서 주기적으로 구동한다.

use std::env;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use living_world_ai_client::{
    AiGateway, AiTelemetry, BuildError, build_client, provider_key_report,
};
use living_world_domain::world::static_world;
use living_world_protocol::{AiMode, EventSeq};
use living_world_storage::{
    AiUsageStore, CharacterRegistry, NpcMemoryStore, PgStorage, StorageError, WorldStorage,
};
use thiserror::Error;
use tokio::signal;
use tokio::time::sleep;

use crate::chief::{ChiefMemory, propose_chiefs};
use crate::config::Config;
use crate::dialogue::DialogueMemory;
use crate::staging::{Story, stage_new_events};
use crate::usage::{flush, report_status, spawn_flusher};
use crate::world::{WorldMemory, propose_world};

/// 시작할 때 NPC 기억을 채우려고 읽는 최근 이벤트 수.
const MEMORY_SEED_EVENTS: u32 = 200;

/// 새 사건 이벤트를 확인하는 간격 (실시간).
const STAGING_POLL: Duration = Duration::from_secs(5);

/// 실행 중 오류.
#[derive(Debug, Error)]
pub enum RunError {
    #[error(transparent)]
    Client(#[from] BuildError),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// 설정대로 시작하고 종료 신호(Ctrl-C)까지 기다린다. `AI_MODE=off` 면 DB 도 AI 도 건드리지 않는다.
///
/// # Errors
/// LLM 클라이언트를 만들지 못했거나 DB 연결에 실패했을 때.
pub async fn run(config: Config) -> Result<(), RunError> {
    if let Some(requested) = config.ai.downgraded_from {
        // 키 값은 읽지도 찍지도 않는다: 없다는 사실만 알린다.
        tracing::warn!(requested = ?requested, "AI 공급자 키나 설정이 없어 AI 를 끈다 (규칙·템플릿으로 계속 돈다)");
    }
    let telemetry = AiTelemetry::from_config(&config.ai);
    // 공급자별 키가 있는지만 알린다 (값은 읽지도 찍지도 않는다).
    let providers = provider_key_report(|key| env::var(key).ok());
    for (provider, present) in &providers {
        tracing::info!(provider = %provider, key_present = if *present { "yes" } else { "no" }, "AI 공급자 키");
    }
    telemetry.set_providers(providers);
    let client = build_client(&config.ai, |key| env::var(key).ok(), &telemetry)?;
    let gateway = AiGateway::new(client, config.ai.clone(), telemetry.clone());
    let queue = match &config.database_url {
        Some(url) => {
            let storage = Arc::new(PgStorage::connect(url).await?);
            storage.migrate().await?;
            Some(storage)
        }
        None => None,
    };
    // 사용량 합계는 DB 가 있을 때만 내보낸다 (D-118): 호출 경로는 저장소를 기다리지 않는다.
    let flusher = queue.as_ref().map(|storage| {
        let store: Arc<dyn AiUsageStore> = Arc::clone(storage) as Arc<dyn AiUsageStore>;
        (
            Arc::clone(&store),
            spawn_flusher(telemetry.clone(), store, config.world_id.clone()),
        )
    });
    tracing::info!(mode = ?config.ai.mode, tiers = ?config.ai.tiers, spend_cap_micro_usd = ?config.ai.spend_cap_micro_usd, world = %config.world_id, ?gateway, "ai-worker 대기 중");
    match queue {
        Some(storage) if config.ai.mode != AiMode::Off => {
            tokio::select! {
                _ = signal::ctrl_c() => {}
                () = drive(&gateway, &storage, &config) => {}
            }
        }
        _ => {
            let _ = signal::ctrl_c().await;
        }
    }
    if let Some((store, task)) = flusher {
        task.abort();
        flush(&telemetry, store.as_ref(), &config.world_id).await;
    }
    Ok(())
}

/// 구동 루프: 연출 서술(시작 시점 이후에 기록된 사건 이벤트만, 이미 지난 사건을 되풀이해 부르지 않는다)과
/// AI Chief 제안(켠 세력만)을 5초마다 확인한다.
async fn drive(gateway: &AiGateway, storage: &Arc<PgStorage>, config: &Config) {
    let world_id = config.world_id.as_str();
    let mut memory = ChiefMemory::default();
    let mut world_memory = WorldMemory::default();
    let mut dialogue_memory = dialogue_memory(storage.as_ref(), world_id).await;
    save_dialogue_memory(storage.as_ref(), world_id, &mut dialogue_memory).await;
    // 이야기 흐름은 기본 캐릭터의 기록이다 (엔진이 서술을 입히는 쪽). 캐릭터가 생길 때까지는 쉰다.
    let mut story = story_end(storage.as_ref(), world_id).await;
    loop {
        sleep(STAGING_POLL).await;
        report_status(gateway.telemetry(), storage.as_ref(), world_id, now_ms()).await;
        if story.is_none() {
            story = story_end(storage.as_ref(), world_id).await;
        }
        if let Some((character, cursor)) = story.as_mut() {
            match stage_new_events(
                gateway,
                storage.as_ref(),
                storage.as_ref(),
                Story {
                    world_id,
                    character: *character,
                },
                *cursor,
                &mut dialogue_memory,
                now_ms(),
            )
            .await
            {
                Ok(pass) => *cursor = pass.cursor,
                Err(error) => {
                    tracing::warn!(%error, "연출 서술을 확인하지 못했다 (템플릿 서술로 계속한다)")
                }
            }
        }
        save_dialogue_memory(storage.as_ref(), world_id, &mut dialogue_memory).await;
        if let Err(error) = propose_chiefs(
            gateway,
            storage.as_ref(),
            storage.as_ref(),
            world_id,
            &config.ai_chief,
            &mut memory,
            now_ms(),
        )
        .await
        {
            tracing::warn!(%error, "Chief 제안을 확인하지 못했다 (정책으로 진행한다)");
        }
        if let Err(error) = propose_world(
            gateway,
            storage.as_ref(),
            storage.as_ref(),
            world_id,
            &mut world_memory,
            now_ms(),
        )
        .await
        {
            tracing::warn!(%error, "World 제안을 확인하지 못했다 (규칙 기반 시작으로 진행한다)");
        }
    }
}

/// 이야기 흐름(기본 캐릭터)과 그 기록의 끝 순번: 시작 시점 이후의 사건만 다루려고 지금의 끝을 잡는다. 아직 없으면 `None`.
async fn story_end<S>(storage: &S, world_id: &str) -> Option<(u64, EventSeq)>
where
    S: WorldStorage + CharacterRegistry,
{
    let result = async {
        let Some(character) = storage.primary_character(world_id).await? else {
            return Ok(None);
        };
        let events = storage.recent_events(world_id, character, 1).await?;
        let end = events.last().map_or(EventSeq(0), |event| event.seq);
        Ok::<_, StorageError>(Some((character, end)))
    }
    .await;
    result.unwrap_or_else(|error| {
        tracing::warn!(%error, "이벤트 끝 순번을 읽지 못했다: 연출 서술을 쉬고 다시 본다");
        None
    })
}

/// 주요 NPC 의 기억을 되살린다: 저장본이 있으면 그것을, 없으면(처음 켜거나 읽지 못하면) 최근 이벤트로 채우고 저장 대상으로 표시한다.
/// 읽지 못해도 빈 기억으로 시작한다: 대사는 기억 없이도 만들어진다.
async fn dialogue_memory<S>(storage: &S, world_id: &str) -> DialogueMemory
where
    S: WorldStorage + CharacterRegistry + NpcMemoryStore,
{
    let mut memory = match static_world() {
        Ok(world) => {
            let places = world
                .map
                .locations
                .iter()
                .map(|place| place.name.clone())
                .collect();
            DialogueMemory::new(world.npcs).with_places(places)
        }
        Err(_) => DialogueMemory::default(),
    };
    match storage.npc_memories(world_id).await {
        Ok(records) if !records.is_empty() => {
            memory.restore(records);
            return memory;
        }
        Ok(_) => {}
        Err(error) => {
            tracing::warn!(%error, "저장된 NPC 기억을 읽지 못했다 (최근 이벤트로 채운다)")
        }
    }
    let seed = async {
        let Some(character) = storage.primary_character(world_id).await? else {
            return Ok(Vec::new());
        };
        storage
            .recent_events(world_id, character, MEMORY_SEED_EVENTS)
            .await
    };
    match seed.await {
        Ok(events) => events.iter().for_each(|event| {
            memory.absorb(event);
        }),
        Err(error) => {
            tracing::warn!(%error, "NPC 기억을 채울 이벤트를 읽지 못했다 (빈 기억으로 시작한다)")
        }
    }
    memory.mark_all_unsaved();
    memory
}

/// 바뀐 NPC 기억을 저장한다. 실패하면 표시를 남겨 다음 확인에서 다시 저장한다 (기억은 AI 컨텍스트일 뿐이라 진행을 막지 않는다).
async fn save_dialogue_memory(
    store: &dyn NpcMemoryStore,
    world_id: &str,
    memory: &mut DialogueMemory,
) {
    let unsaved = memory.unsaved();
    if unsaved.is_empty() {
        return;
    }
    match store.save_npc_memories(world_id, &unsaved).await {
        Ok(()) => memory.mark_saved(),
        Err(error) => tracing::warn!(%error, "NPC 기억을 저장하지 못했다 (다음에 다시 저장한다)"),
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}
