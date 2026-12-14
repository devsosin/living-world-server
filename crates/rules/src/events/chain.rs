//! 연쇄: 끝난 사건이 다음 사건을 낳는다. 오크 식량난 → 정찰대 → 경비대 습격 → 국경 긴장 → 국경전.

use living_world_domain::event::{EventOutcome, EventTemplate, WorldEvent};

use super::constants::{
    ESCALATION_PENALTY, ORC_TARGET_REGION, ORC_TARGET_TEMPLATES, TRUCE_MIN_SCORE,
};

/// 국경전의 결과 분기 (protocol `WarOutcome` 과 같은 세 값).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResult {
    DefenseHeld,
    Occupied,
    Truce,
}

/// 낳을 후속 사건: 템플릿 ID 와 물려받을 악화 횟수.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Followup {
    pub template: &'static str,
    pub escalation: u8,
    /// 후속 사건이 옮겨 가는 지역 (없으면 앞 사건과 같은 지역).
    pub region: Option<&'static str>,
}

/// 기한에 못 끝낸 국경전의 분기: 진행도(%)에서 앞 단계 악화 감점을 뺀 점수가 기준 이상이면 휴전, 아니면 점령.
pub fn conflict_result(event: &WorldEvent) -> ConflictResult {
    if event.progress >= event.goal {
        return ConflictResult::DefenseHeld;
    }
    let percent = (event.progress_ratio() * 100.0) as i32;
    let score = percent - i32::from(event.escalation) * ESCALATION_PENALTY;
    if score >= TRUCE_MIN_SCORE {
        ConflictResult::Truce
    } else {
        ConflictResult::Occupied
    }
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
