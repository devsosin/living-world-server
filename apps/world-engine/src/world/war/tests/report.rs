//! `war_report` 계약: sides[0] 은 공격측, front 는 공격측 몫 0~1, 사기 0~100, 한국어 템플릿 문장.

use living_world_protocol::{EventBody, WarOutcome, WarStatus};

use super::*;

#[test]
fn reports_follow_the_wire_contract() {
    let (mut state, id) = conflict_world(0);
    advance(&mut state, 48);
    let all = reports(&state);
    assert!(all.len() >= 2);
    let mut previous = 0.5;
    for event in &all {
        let EventBody::WarReport {
            event_id,
            sides,
            front,
            status,
            outcome,
            ..
        } = &event.body
        else {
            unreachable!()
        };
        assert_eq!(event_id.0, id.0);
        // sides[0] 은 언제나 공격측(오크), sides[1] 은 방어측(왕국).
        assert_eq!(
            (sides[0].faction.clone(), sides[1].faction.clone()),
            (orcs(), kingdom())
        );
        assert!((0.0..=1.0).contains(front));
        assert!(sides.iter().all(|s| s.morale <= 100));
        assert_eq!(*status == WarStatus::Ended, outcome.is_some());
        assert!(event.text.ends_with('.') && !event.text.contains('{'));
        previous = *front;
    }
    // 점령 = 전선 1.0 (방어측 거점이 무너짐), 시작은 0.5.
    assert!((previous - 1.0).abs() < 0.11, "{previous}");
    let json = serde_json::to_value(&all[0].body).unwrap();
    assert!(json["payload"]["front"].is_number() || json["front"].is_number());
}

#[test]
fn defense_held_pushes_the_front_back_toward_the_start() {
    let (mut state, _) = conflict_world(1);
    help(&mut state, 10);
    advance(&mut state, 48);
    let last = reports(&state).pop().unwrap();
    let EventBody::WarReport { front, outcome, .. } = last.body else {
        unreachable!()
    };
    assert_eq!(outcome, Some(WarOutcome::DefenseHeld));
    assert!(front < 0.5, "{front}");
}

#[test]
fn report_lines_are_korean_templates_grounded_in_the_numbers() {
    let (mut state, _) = conflict_world(0);
    advance(&mut state, 48);
    let lines: Vec<String> = reports(&state).into_iter().map(|e| e.text).collect();
    assert!(
        lines[0].starts_with("붉은엄니 부족이 북쪽 숲 지대를 공격했다 — 전선 "),
        "{lines:#?}"
    );
    for line in &lines {
        assert!(
            line.contains("붉은엄니 부족 ") && line.contains("아르덴 왕국 "),
            "{line}"
        );
        assert!(line.chars().any(|c| ('가'..='힣').contains(&c)));
    }
    assert!(
        lines.last().unwrap().contains("함락했다") && lines.last().unwrap().contains("단계 종결"),
        "{lines:#?}"
    );
}
