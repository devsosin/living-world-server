//! 전투가 끝날 때 기록을 만들어 저장한다. 저장에 실패해도 전투 결과에는 영향이 없다 (`false` 만 돌려준다).

use living_world_protocol::{
    BattleEndInfo, BattlePlace, BattleReplay, BattleResult, PROTOCOL_VERSION, REPLAY_FORMAT_VERSION,
};
use living_world_rules::battle::{BattleCommand, BattleSetup, Tick};
use living_world_storage::{BattleRecord, BattleRecordMeta, BattleRecordStore, RetentionLimits};
use tokio::task::spawn_blocking;

use super::codec::{SeedLog, encode_replay, encode_seed_log};
use super::constants::{HIGHLIGHT_UNITS, MAX_RECORD_BYTES, RETAIN_NORMAL, RETAIN_PROTECTED};
use super::thin::{THIN_STRIDES, thin_positions};

/// 저장에 필요한 것: 전투가 끝난 시점의 값들.
pub struct Finished {
    pub world_id: String,
    pub ended_at_ms: i64,
    pub rule_version: u32,
    pub setup: BattleSetup,
    pub commands: Vec<(Tick, BattleCommand)>,
    pub replay: BattleReplay,
    pub end: BattleEndInfo,
    pub place: Option<BattlePlace>,
}

/// 기록을 압축해 저장한다. 저장했으면 `true`.
pub async fn save(store: &dyn BattleRecordStore, finished: Finished) -> bool {
    save_within(store, finished, MAX_RECORD_BYTES).await
}

/// `save` 인데 본문 상한을 정한다. 넘으면 위치 델타를 솎아 다시 부호화하고, 그래도 넘으면 저장하지 않는다.
pub async fn save_within(store: &dyn BattleRecordStore, finished: Finished, limit: usize) -> bool {
    let world_id = finished.world_id.clone();
    let battle_id = finished.end.battle_id.0;
    // 큰 전투의 직렬화·압축은 워커를 막지 않게 블로킹 풀에서 한다.
    let built = spawn_blocking(move || build(finished, limit)).await;
    let record = match built {
        Ok(Some(record)) => record,
        Ok(None) => return false,
        Err(error) => {
            tracing::error!(%error, battle_id, "전투 기록 만들기가 중단됐다");
            return false;
        }
    };
    let limits = RetentionLimits {
        normal: RETAIN_NORMAL,
        protected: RETAIN_PROTECTED,
    };
    match store.save_battle_record(&world_id, &record, limits).await {
        Ok(_) => true,
        Err(error) => {
            tracing::error!(%error, battle_id, "전투 기록을 저장하지 못했다");
            false
        }
    }
}

/// 저장할 기록을 만든다. 상한을 넘거나 인코딩이 실패하면 `None`.
fn build(finished: Finished, limit: usize) -> Option<BattleRecord> {
    let Finished {
        world_id: _,
        ended_at_ms,
        rule_version,
        setup,
        commands,
        replay,
        end,
        place,
    } = finished;
    let units = u32::try_from(setup.participants.len()).ok()?;
    let character_id = setup
        .participants
        .iter()
        .find(|participant| participant.is_player_character)?
        .id
        .0;
    let highlight = units as usize >= HIGHLIGHT_UNITS
        || setup
            .participants
            .iter()
            .any(|participant| participant.bounty.boss);
    let payload = fit(&replay, limit, end.battle_id.0)?;
    let seed_log = encode_seed_log(&SeedLog {
        rule_version,
        setup,
        commands,
    })
    .inspect_err(|error| tracing::error!(%error, "시드 로그를 인코딩하지 못했다"))
    .ok()?;
    let meta = BattleRecordMeta {
        battle_id: end.battle_id.0,
        character_id,
        ended_at_ms,
        rule_version,
        protocol_version: PROTOCOL_VERSION,
        format_version: REPLAY_FORMAT_VERSION,
        units,
        ticks: end.tick,
        result: serde_json::to_value(&end.result).ok()?,
        summary: summary(&end.result, units, end.tick),
        highlight,
        place: place.and_then(|place| serde_json::to_value(place).ok()),
        size_bytes: payload.len() as u64,
    };
    Some(BattleRecord {
        meta,
        payload,
        seed_log,
    })
}

/// 본문을 부호화한다. 상한을 넘으면 위치 델타를 2·4·8틱 간격으로 솎아 다시 부호화하고, 그래도 넘으면 `None`.
fn fit(replay: &BattleReplay, limit: usize, battle_id: u64) -> Option<Vec<u8>> {
    let encode = |replay: &BattleReplay| {
        encode_replay(replay)
            .inspect_err(|error| tracing::error!(%error, "전투 기록을 인코딩하지 못했다"))
            .ok()
    };
    let full = encode(replay)?;
    if full.len() <= limit {
        return Some(full);
    }
    for stride in THIN_STRIDES {
        let thinned = encode(&thin_positions(replay, stride))?;
        if thinned.len() <= limit {
            tracing::warn!(
                full = full.len(),
                size = thinned.len(),
                stride,
                battle_id,
                "전투 기록이 상한을 넘어 위치 델타를 솎아 저장한다"
            );
            return Some(thinned);
        }
    }
    tracing::warn!(
        size = full.len(),
        limit,
        battle_id,
        "전투 기록이 상한을 넘어 저장하지 않는다"
    );
    None
}

/// 목록의 한 줄 요약.
fn summary(result: &BattleResult, units: u32, ticks: u32) -> String {
    let label = match result {
        BattleResult::Victory { .. } => "승리",
        BattleResult::Defeat { .. } => "패배",
        BattleResult::Fled => "도주",
        BattleResult::Draw => "무승부",
    };
    format!("{label} · 유닛 {units} · {ticks}틱")
}
