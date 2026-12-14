//! 세계 사건 (design/09): 원인·참여 세력·영향 지역·상태·해결 조건·기한을 가진 데이터와 템플릿.
//! 상태 전이와 판정은 `rules::events` 가 한다. 여기는 값과 정적 템플릿만 둔다.

mod template;
mod templates;
mod types;

pub use template::{ContributionWeights, DeadlineRule, EventScope, EventTemplate, NextEvents};
pub use templates::{SPAWNABLE_TEMPLATES, template, templates};
pub use types::{ContributionKind, EventContribution, EventOutcome, EventState, WorldEvent};

#[cfg(test)]
mod tests;
