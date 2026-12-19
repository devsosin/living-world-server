//! 월드 영속: 상태 문서(`doc`), 쓰기 길(`persister`), 시작 복원(`start`). 저장소는 `storage` 포트 뒤에 있다.

mod catch_up;
mod doc;
mod enroll;
mod errors;
mod persister;
mod relocate;
mod start;

pub use catch_up::{CatchUpPlan, plan};
pub use doc::starting_character;
pub use enroll::{EnrollError, StartingKit};
pub use errors::PersistError;
pub use persister::Persister;
pub use start::{Opened, SavedClock, open};

#[cfg(test)]
mod tests;
