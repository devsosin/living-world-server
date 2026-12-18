//! 다시 보기 기록 조회: 목록과 재생 본문. 참가한 본인 캐릭터의 기록만 보인다 (남의 기록은 없는 것처럼 404).

use living_world_protocol::{BattleId, BattleRecordList, BattleRecordQuery, BattleRecordSummary};
use living_world_rules::battle::constants::RULE_VERSION;
use living_world_storage::{BattleRecordMeta, BattleRecordStore};

use crate::battle::record::{DEFAULT_LIST_LIMIT, MAX_LIST_LIMIT};
use crate::world::{Player, Seat, WorldError, WorldStore};

/// 재생 응답: 압축 본문과 그 기록의 버전.
#[derive(Debug)]
pub(crate) struct ReplayBody {
    pub payload: Vec<u8>,
    pub rule_version: u32,
    pub format_version: u32,
    /// 기록한 규칙 버전이 지금 서버와 다르다.
    pub rule_outdated: bool,
}

/// 캐릭터의 기록 목록 (최신순, 쪽 단위).
pub(crate) async fn list(
    world_id: &str,
    store: &WorldStore,
    player: &Player,
    records: &dyn BattleRecordStore,
    requested: u64,
    query: BattleRecordQuery,
) -> Result<BattleRecordList, WorldError> {
    own(store, player, requested).await?;
    let limit = query
        .limit
        .unwrap_or(DEFAULT_LIST_LIMIT)
        .clamp(1, MAX_LIST_LIMIT);
    // 한 건 더 읽어 다음 쪽이 있는지 안다.
    let mut metas = records
        .list_battle_records(world_id, requested, query.before, limit + 1)
        .await
        .map_err(unavailable)?;
    let next_before = (metas.len() > limit as usize).then(|| {
        metas.truncate(limit as usize);
        metas.last().map(|meta| BattleId(meta.battle_id))
    });
    Ok(BattleRecordList {
        battles: metas.into_iter().filter_map(summary).collect(),
        current_rule_version: RULE_VERSION,
        next_before: next_before.flatten(),
    })
}

/// 기록 하나의 재생 본문. 없거나 남의 기록이면 `NotFound`.
pub(crate) async fn replay(
    world_id: &str,
    store: &WorldStore,
    player: &Player,
    records: &dyn BattleRecordStore,
    battle_id: u64,
) -> Result<ReplayBody, WorldError> {
    let missing = || WorldError::NotFound(format!("battle {battle_id}"));
    let (meta, payload) = records
        .battle_record(world_id, battle_id)
        .await
        .map_err(unavailable)?
        .ok_or_else(missing)?;
    own(store, player, meta.character_id)
        .await
        .map_err(|_| missing())?;
    Ok(ReplayBody {
        payload,
        rule_version: meta.rule_version,
        format_version: meta.format_version,
        rule_outdated: meta.rule_version != RULE_VERSION,
    })
}

/// 요청한 캐릭터가 요청자의 캐릭터인가 (아니면 있는지도 알려 주지 않는다).
async fn own(store: &WorldStore, player: &Player, requested: u64) -> Result<(), WorldError> {
    let by_request = Player {
        caller: player.caller.clone(),
        character: Some(requested),
    };
    Seat::new(store, &by_request)
        .run(|_| ())
        .await
        .map_err(|_| WorldError::NotFound(format!("character {requested}")))
}

fn summary(meta: BattleRecordMeta) -> Option<BattleRecordSummary> {
    Some(BattleRecordSummary {
        battle_id: BattleId(meta.battle_id),
        ended_at_ms: meta.ended_at_ms,
        result: serde_json::from_value(meta.result).ok()?,
        summary: meta.summary,
        units: meta.units,
        ticks: meta.ticks,
        highlight: meta.highlight,
        size_bytes: meta.size_bytes,
        rule_version: meta.rule_version,
        format_version: meta.format_version,
        rule_outdated: meta.rule_version != RULE_VERSION,
        place: meta
            .place
            .and_then(|place| serde_json::from_value(place).ok()),
    })
}

fn unavailable(error: living_world_storage::StorageError) -> WorldError {
    tracing::error!(%error, "전투 기록을 읽지 못했다");
    WorldError::Unavailable
}
