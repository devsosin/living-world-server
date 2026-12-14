//! 사건 템플릿 데이터: 지역 사건 5종과 오크 분쟁 연쇄 5단계. 수치는 가설이다 (open-questions 85번).

use super::template::{ContributionWeights, DeadlineRule, EventScope, EventTemplate, NextEvents};

const NO_NEXT: NextEvents = NextEvents {
    on_success: None,
    on_setback: None,
};

/// 조건이 맞으면 스스로 시작하는 템플릿 (연쇄 중간 단계는 앞 사건이 끝나야 시작한다).
pub const SPAWNABLE_TEMPLATES: [&str; 6] = [
    "orc_food_shortage",
    "scout_patrol",
    "monster_surge",
    "supply_shortage",
    "trade_route_closed",
    "wounded_traveler",
];

const TEMPLATES: [EventTemplate; 10] = [
    // 지역 사건 5종
    EventTemplate {
        id: "scout_patrol",
        title: "국경 정찰 요청",
        scope: EventScope::Region,
        hostile: false,
        duration_hours: 24,
        goal: 100,
        weights: weights(0, 50, 0),
        on_deadline: DeadlineRule::Expire,
        next: NO_NEXT,
        risk_bonus: 0,
        trade_restricted: false,
        is_conflict: false,
    },
    EventTemplate {
        id: "supply_shortage",
        title: "마을 보급 부족",
        scope: EventScope::Region,
        hostile: false,
        duration_hours: 48,
        goal: 300,
        weights: weights(1, 0, 0),
        on_deadline: DeadlineRule::Expire,
        next: NO_NEXT,
        risk_bonus: 0,
        trade_restricted: false,
        is_conflict: false,
    },
    EventTemplate {
        id: "monster_surge",
        title: "몬스터 급증",
        scope: EventScope::Region,
        hostile: true,
        duration_hours: 36,
        goal: 240,
        weights: weights(0, 10, 40),
        on_deadline: DeadlineRule::Expire,
        next: NO_NEXT,
        risk_bonus: 1,
        trade_restricted: false,
        is_conflict: false,
    },
    EventTemplate {
        id: "trade_route_closed",
        title: "교역로 폐쇄",
        scope: EventScope::Region,
        hostile: true,
        duration_hours: 36,
        goal: 200,
        weights: weights(0, 20, 50),
        on_deadline: DeadlineRule::Expire,
        next: NO_NEXT,
        risk_bonus: 0,
        trade_restricted: true,
        is_conflict: false,
    },
    EventTemplate {
        id: "wounded_traveler",
        title: "길 위의 부상자",
        scope: EventScope::Personal,
        hostile: false,
        duration_hours: 12,
        goal: 60,
        weights: weights(3, 0, 0),
        on_deadline: DeadlineRule::Expire,
        next: NO_NEXT,
        risk_bonus: 0,
        trade_restricted: false,
        is_conflict: false,
    },
    // 오크 분쟁 연쇄: 식량난 → 정찰대 → 경비대 습격 → 국경 긴장 → 국경전
    EventTemplate {
        id: "orc_food_shortage",
        title: "오크 식량난",
        scope: EventScope::Region,
        hostile: false,
        duration_hours: 36,
        goal: 300,
        weights: weights(1, 20, 0),
        on_deadline: DeadlineRule::Expire,
        next: setback("orc_scout_party"),
        risk_bonus: 0,
        trade_restricted: false,
        is_conflict: false,
    },
    EventTemplate {
        id: "orc_scout_party",
        title: "오크 정찰대",
        scope: EventScope::Region,
        hostile: true,
        duration_hours: 24,
        goal: 160,
        weights: weights(0, 30, 80),
        on_deadline: DeadlineRule::Expire,
        next: setback("orc_guard_attack"),
        risk_bonus: 1,
        trade_restricted: false,
        is_conflict: false,
    },
    EventTemplate {
        id: "orc_guard_attack",
        title: "경비대 습격",
        scope: EventScope::Region,
        hostile: true,
        duration_hours: 24,
        goal: 240,
        weights: weights(0, 20, 60),
        on_deadline: DeadlineRule::Fail,
        next: setback("orc_border_pressure"),
        risk_bonus: 1,
        trade_restricted: false,
        is_conflict: false,
    },
    EventTemplate {
        id: "orc_border_pressure",
        title: "국경 긴장",
        scope: EventScope::Region,
        hostile: true,
        duration_hours: 24,
        goal: 200,
        weights: weights(1, 20, 40),
        on_deadline: DeadlineRule::Expire,
        // 막았든 못 막았든 긴장은 국경전으로 이어진다 (막았으면 앞서 쌓은 점수가 유리하다).
        next: NextEvents {
            on_success: Some("orc_border_conflict"),
            on_setback: Some("orc_border_conflict"),
        },
        risk_bonus: 2,
        trade_restricted: true,
        is_conflict: false,
    },
    EventTemplate {
        id: "orc_border_conflict",
        title: "회색 협곡 국경전",
        scope: EventScope::Region,
        hostile: true,
        duration_hours: 48,
        goal: 400,
        weights: weights(1, 20, 40),
        on_deadline: DeadlineRule::Fail,
        next: NO_NEXT,
        risk_bonus: 2,
        trade_restricted: true,
        is_conflict: true,
    },
];

const fn weights(supply: u32, scout: u32, hunt: u32) -> ContributionWeights {
    ContributionWeights {
        supply,
        scout,
        hunt,
    }
}

const fn setback(next: &'static str) -> NextEvents {
    NextEvents {
        on_success: None,
        on_setback: Some(next),
    }
}

/// 모든 템플릿.
pub fn templates() -> &'static [EventTemplate] {
    &TEMPLATES
}

/// ID 로 템플릿을 찾는다.
pub fn template(id: &str) -> Option<&'static EventTemplate> {
    TEMPLATES.iter().find(|template| template.id == id)
}
