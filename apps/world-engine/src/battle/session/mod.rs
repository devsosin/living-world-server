//! 전투 하나의 세션: 상태·입력 로그(`Session`)와 그것을 고정 틱으로 돌리는 태스크(`run`).

mod run;
mod state;

pub(super) use run::{Context, spawn};

#[cfg(test)]
mod tests;
