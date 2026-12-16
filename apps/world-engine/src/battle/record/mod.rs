//! 전투 기록 (SRV-151, design/31): 틱마다 컴팩트 델타를 쌓고(`Recorder`, protocol), 끝나면 압축해 저장한다(`save`).
//! 시드·명령 로그는 서버 전용 칸에만 두고(`codec::SeedLog`), 다시 돌려 검증한다(`verify`).

pub(in crate::battle) mod codec;
mod constants;
mod save;
mod thin;
mod verify;

pub use constants::{DEFAULT_LIST_LIMIT, MAX_LIST_LIMIT};
#[cfg(test)]
pub(in crate::battle) use save::save_within;
pub use save::{Finished, save};
pub use verify::{StoredVerifyError, Verdict, VerifyError, verify, verify_stored};
