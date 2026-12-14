//! 행동 API: `POST /worlds/{world_id}/actions` 의 요청과 성공 응답.

mod id;
mod request;
mod response;

pub use id::ActionId;
pub use request::{ActionRequest, TrapChoice};
pub use response::{ActionAccepted, ActionJobId, ActionResponse};

#[cfg(test)]
mod tests;
