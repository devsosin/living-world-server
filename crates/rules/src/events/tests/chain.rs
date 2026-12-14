//! 오크 분쟁 연쇄가 엔진 없이 규칙만으로 종결 상태에 도달한다.

use living_world_domain::event::{ContributionKind, EventOutcome, EventState, template};
use living_world_domain::ids::EventId;
use living_world_domain::time::GameTime;

use super::*;

const FULL_CHAIN: [&str; 5] = [
    "orc_food_shortage",
    "orc_scout_party",
    "orc_guard_attack",
    "orc_border_pressure",
    "orc_border_conflict",
];

/// 연쇄를 끝까지 돌린다: 단계마다 `help(템플릿 ID)` 가 정한 기여를 하고, 시한이 되면 정산해 후속 사건으로 넘어간다.
fn run_chain(help: impl Fn(&str) -> Option<(ContributionKind, u32)>) -> (Vec<String>, WorldEvent) {
    let mut now = 0;
    let mut current = event("orc_food_shortage", now);
    let mut seen = vec![current.template.0.clone()];
    loop {
        let t = template(&current.template.0).unwrap();
        if let Some((kind, amount)) = help(t.id) {
            contribute(&mut current, t, WHO, kind, amount, GameTime(now + 1)).unwrap();
        }
        now = current.deadline.0;
        let closing = settle(&mut current, t, GameTime(now)).unwrap().unwrap();
        let Some(next) = followup(t, &current, closing.outcome) else {
            return (seen, current);
        };
        let nt = template(next.template).unwrap();
        let mut following = open(
            nt,
            EventId::new(format!("evt_{}", seen.len() + 1)),
            current.region.clone(),
            current.factions.clone(),
            GameTime(now),
            Some(current.id.clone()),
            next.escalation,
        );
        activate(&mut following).unwrap();
        seen.push(next.template.to_owned());
        current = following;
    }
}

#[test]
fn nobody_helps_and_the_orcs_occupy_the_gorge() {
    let (seen, last) = run_chain(|_| None);
    assert_eq!(seen, FULL_CHAIN);
    assert_eq!(last.state, EventState::Resolved);
    assert_eq!(last.outcome, Some(EventOutcome::Failure));
    assert_eq!(conflict_result(&last), ConflictResult::Occupied);
    assert_eq!(last.escalation, 4);
}

#[test]
fn feeding_the_orcs_early_ends_the_chain() {
    let (seen, last) =
        run_chain(|id| (id == "orc_food_shortage").then_some((ContributionKind::Supply, 300)));
    assert_eq!(seen, ["orc_food_shortage"]);
    assert_eq!(last.outcome, Some(EventOutcome::Success));
}

#[test]
fn hunting_the_scouts_ends_the_chain() {
    let (seen, last) =
        run_chain(|id| (id == "orc_scout_party").then_some((ContributionKind::Hunt, 2)));
    assert_eq!(seen, ["orc_food_shortage", "orc_scout_party"]);
    assert_eq!(last.outcome, Some(EventOutcome::Success));
}

#[test]
fn strong_help_at_the_conflict_holds_the_defense() {
    let (seen, last) =
        run_chain(|id| (id == "orc_border_conflict").then_some((ContributionKind::Hunt, 10)));
    assert_eq!(seen, FULL_CHAIN);
    assert_eq!(last.outcome, Some(EventOutcome::Success));
    assert_eq!(conflict_result(&last), ConflictResult::DefenseHeld);
}

#[test]
fn middling_help_at_the_conflict_ends_in_a_truce() {
    // 점수: 진행도 % - 악화 4 × 10 ≥ 40 → 진행도 80% 이상(= 320 점 이상)이면 휴전.
    let (_, last) =
        run_chain(|id| (id == "orc_border_conflict").then_some((ContributionKind::Hunt, 8)));
    assert_eq!(conflict_result(&last), ConflictResult::Truce);
    assert_eq!(last.state, EventState::Expired);
    assert_eq!(last.outcome, Some(EventOutcome::Expired));
}

#[test]
fn holding_back_the_pressure_keeps_the_conflict_cheaper() {
    // 국경 긴장 단계에서 막으면(성공) 국경전으로 가되 악화는 그만큼 적다.
    let (seen, last) =
        run_chain(|id| (id == "orc_border_pressure").then_some((ContributionKind::Hunt, 5)));
    assert_eq!(seen, FULL_CHAIN);
    assert_eq!(last.escalation, 3);
}
