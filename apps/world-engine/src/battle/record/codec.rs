//! 기록 본문·seed_log 의 바이트 표현: JSON → zstd.

use std::io;

use living_world_protocol::BattleReplay;
use living_world_rules::battle::{BattleCommand, BattleSetup, Tick};
use serde::{Deserialize, Serialize};

use super::constants::ZSTD_LEVEL;

/// 서버 전용 시드·명령 로그 (D-095 C): 같은 `rule_version` 이면 이것만으로 전투를 다시 돌려 같은 결과를 얻는다.
/// 재생 API·클라이언트에는 내리지 않는다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeedLog {
    pub rule_version: u32,
    pub setup: BattleSetup,
    pub commands: Vec<(Tick, BattleCommand)>,
}

/// 기록 본문을 JSON 으로 만들어 zstd 로 압축한다.
///
/// # Errors
/// 직렬화·압축 실패.
pub fn encode_replay(replay: &BattleReplay) -> io::Result<Vec<u8>> {
    compress(&serde_json::to_vec(replay)?)
}

/// `encode_replay` 의 반대.
///
/// # Errors
/// 압축이 깨졌거나 JSON 이 형식과 다를 때.
pub fn decode_replay(bytes: &[u8]) -> io::Result<BattleReplay> {
    Ok(serde_json::from_slice(&zstd::decode_all(bytes)?)?)
}

pub fn encode_seed_log(log: &SeedLog) -> io::Result<Vec<u8>> {
    compress(&serde_json::to_vec(log)?)
}

pub fn decode_seed_log(bytes: &[u8]) -> io::Result<SeedLog> {
    Ok(serde_json::from_slice(&zstd::decode_all(bytes)?)?)
}

fn compress(raw: &[u8]) -> io::Result<Vec<u8>> {
    zstd::encode_all(raw, ZSTD_LEVEL)
}
