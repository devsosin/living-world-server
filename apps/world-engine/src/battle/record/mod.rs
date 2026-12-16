//! 전투 기록 (SRV-151, design/31): 틱마다 컴팩트 델타를 쌓고(`Recorder`, protocol), 끝나면 압축해 저장한다(`save`).
//! 시드·명령 로그는 서버 전용 칸에만 두고(`codec::SeedLog`), 다시 돌려 검증한다(`verify`).

mod codec;
mod constants;
mod prune;
mod save;
mod verify;

pub use constants::{DEFAULT_LIST_LIMIT, MAX_LIST_LIMIT};
pub use prune::{prune_expired, spawn_pruner};
pub use save::{Finished, save};
pub use verify::{Verdict, VerifyError, verify};

#[cfg(test)]
pub use codec::{SeedLog, decode_replay, decode_seed_log, encode_replay, encode_seed_log};
