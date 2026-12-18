//! ai-worker: AI 에게 제안을 받아 명령 큐(D-105 A)로 world-engine 에 제출한다. 상태는 직접 바꾸지 않는다.
//!
//! 이 이슈(SRV-67)의 범위는 호출·제출 한 건의 경로(`propose_and_submit`)까지다. 계층별 호출 주기·입력 요약 구동은
//! Chief(SRV-68)·World(SRV-69) 이슈가 이 위에 얹는다. 키가 없거나 `AI_MODE=off` 면 아무것도 호출하지 않는다.

mod chief;
mod config;
mod dialogue;
mod quest;
mod run;
mod staging;
mod submit;
mod usage;
mod world;

pub use chief::{ChiefMemory, ChiefPass, propose_chiefs};
pub use config::{Config, ConfigError};
pub use dialogue::DialogueMemory;
pub use quest::{QuestAsk, offer_quest};
pub use run::{RunError, run};
pub use staging::{StagingPass, Story, stage_and_submit, stage_new_events, staged_kind};
pub use submit::{ProposalJob, SubmitError, propose_and_submit};
pub use usage::{flush, report_status, spawn_flusher};
pub use world::{WorldMemory, WorldPass, propose_world};
