//! 연쇄: 끝난 사건이 다음 사건을 낳는다. 오크 식량난 → 정찰대 → 경비대 습격 → 국경 긴장 → 국경전.

use living_world_domain::event::{EventOutcome, EventTemplate, WorldEvent};

use super::constants::{ORC_TARGET_REGION, ORC_TARGET_TEMPLATES};

/// 낳을 후속 사건: 템플릿 ID 와 물려받을 악화 횟수.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Followup {
    pub template: &'static str,
    pub escalation: u8,
    /// 후속 사건이 옮겨 가는 지역 (없으면 앞 사건과 같은 지역).
    pub region: Option<&'static str>,
}

/// 종결된 사건이 낳는 다음 사건. 성공은 템플릿이 정한 경우에만 잇고, 실패·만료는 악화 횟수를 하나 올려 넘긴다.
pub fn followup(
    template: &EventTemplate,
    event: &WorldEvent,
    outcome: EventOutcome,
) -> Option<Followup> {
    let (next, escalation) = match outcome {
        EventOutcome::Success => (template.next.on_success, event.escalation),
        EventOutcome::Failure | EventOutcome::Expired => {
            (template.next.on_setback, event.escalation.saturating_add(1))
        }
    };
    next.map(|template| Followup {
        template,
        escalation,
        region: ORC_TARGET_TEMPLATES
            .contains(&template)
            .then_some(ORC_TARGET_REGION),
    })
}
