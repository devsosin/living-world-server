//! 시드·명령 로그로 전투를 다시 돌려 저장된 기록과 비트 단위로 같은지 확인한다 (D-095 C: 서버 전용 점검).
//! 규칙 버전이 다르면 같은 결과를 기대할 수 없으므로 같은지 비교하지 않고 그렇다고 알린다.

use std::io;

use living_world_protocol::Recorder;
use living_world_protocol::{BattleFrame, BattleReplay, BattleSnapshot};
use living_world_rules::battle::constants::{REPLAYABLE_RULE_VERSIONS, RULE_VERSION};
use living_world_rules::battle::{BattleError, replay_logged, start_battle};
use living_world_storage::{BattleRecordStore, StorageError};

use super::codec::{SeedLog, decode_replay, decode_seed_log};
use super::thin::{THIN_STRIDES, thin_positions};

/// 다시 돌려 본 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// 기록한 규칙 버전(16·17·18)의 식으로 다시 돌린 기록이 저장본과 완전히 같다.
    Identical,
    /// 같은 규칙 버전인데 다르다: 비결정 요소나 저장 버그다.
    Diverged,
    /// 기록한 규칙 버전이 재생을 지원하지 않는 옛 버전이라 다시 돌리지 않았다. 저장된 스트림은 그때 모습 그대로 재생된다.
    RuleVersionChanged { recorded: u32, current: u32 },
}

/// 다시 돌리기 실패.
#[derive(Debug, thiserror::Error)]
pub enum VerifyError {
    #[error("기록을 읽을 수 없다: {0}")]
    Unreadable(#[from] io::Error),
    #[error("전투를 다시 돌리지 못했다: {0}")]
    Battle(#[from] BattleError),
}

/// `verify_stored` 실패.
#[derive(Debug, thiserror::Error)]
pub enum StoredVerifyError {
    #[error("저장소 오류: {0}")]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Verify(#[from] VerifyError),
}

/// `seed_log` 로 전투를 다시 돌려 `payload`(저장된 압축 본문)와 비교한다.
///
/// # Errors
/// 기록이 깨졌거나 규칙이 전투를 다시 돌리지 못할 때.
pub fn verify(seed_log: &[u8], payload: &[u8]) -> Result<Verdict, VerifyError> {
    let mut log = decode_seed_log(seed_log)?;
    // 규칙 버전별 분기: 지원하는 옛 버전(16)은 그 버전의 식으로 다시 돌린다 (설정에 버전을 맞춘다).
    if !REPLAYABLE_RULE_VERSIONS.contains(&log.rule_version) {
        return Ok(Verdict::RuleVersionChanged {
            recorded: log.rule_version,
            current: RULE_VERSION,
        });
    }
    log.setup.config.rule_version = log.rule_version;
    let stored = decode_replay(payload)?;
    let fresh = resimulate(log)?;
    // 상한을 넘어 위치 델타를 솎아 저장한 기록은 솎은 사본과 같으면 같은 것으로 본다 (`thin`).
    let same = fresh == stored
        || THIN_STRIDES
            .iter()
            .any(|stride| thin_positions(&fresh, *stride) == stored);
    Ok(if same {
        Verdict::Identical
    } else {
        Verdict::Diverged
    })
}

/// 저장소의 기록 하나를 불러 다시 돌려 본다 (관리자 CLI `verify-battle` 이 쓴다). 기록이 없으면 `None`.
///
/// # Errors
/// 저장소 오류, 깨진 기록, 다시 돌리기 실패.
pub async fn verify_stored(
    records: &dyn BattleRecordStore,
    world_id: &str,
    battle_id: u64,
) -> Result<Option<Verdict>, StoredVerifyError> {
    let Some((_, payload)) = records.battle_record(world_id, battle_id).await? else {
        return Ok(None);
    };
    let Some(seed_log) = records.battle_seed_log(world_id, battle_id).await? else {
        return Ok(None);
    };
    Ok(Some(verify(&seed_log, &payload)?))
}

/// 시드·명령 로그로 전투를 끝까지 다시 돌리며 기록기로 재생 본문을 만든다 (엔진이 전투 중에 한 것과 같은 길).
///
/// # Errors
/// 규칙이 전투를 시작·진행하지 못할 때.
pub fn resimulate(log: SeedLog) -> Result<BattleReplay, BattleError> {
    let initial = BattleSnapshot::from(&start_battle(log.setup.clone())?);
    let mut recorder = Recorder::new(&initial);
    let (state, ticks) = replay_logged(log.setup, &log.commands)?;
    let mut previous: Option<Vec<_>> = None;
    for result in ticks {
        let frame = BattleFrame::from_tick(state.battle_id, &result, previous.as_deref());
        recorder.push(&frame);
        previous = Some(result.units);
    }
    Ok(recorder.finish())
}
