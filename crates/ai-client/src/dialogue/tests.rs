use super::*;
use crate::llm::THINKING_HEADROOM_TOKENS;

fn brief() -> DialogueBrief {
    DialogueBrief {
        speaker: "교관 하이델".into(),
        role: "class_instructor".into(),
        traits: vec!["엄격함".into()],
        memory: vec!["플레이어와 2번 이야기를 나눴다.".into()],
        lines: vec![
            "모험가인가. 무엇이 궁금한가?".into(),
            "서두르지 마라.".into(),
        ],
    }
}

#[test]
fn the_request_is_small_tier_versioned_and_carries_persona_memory_and_the_template() {
    let request = dialogue_request(&brief());
    assert_eq!(request.prompt_version.as_deref(), Some(PROMPT_DIALOGUE));
    let user = &request.messages.last().unwrap().content;
    for part in ["교관 하이델", "엄격함", "2번 이야기", "무엇이 궁금한가"] {
        assert!(user.contains(part), "{part}");
    }
}

#[test]
fn memory_is_trimmed_to_the_context_cap_keeping_the_front() {
    let lines: Vec<String> = (0..10).map(|n| format!("{n}{}", "가".repeat(59))).collect();
    let kept = trim_memory(lines.clone());
    assert!(kept.iter().map(|l| l.chars().count()).sum::<usize>() <= MAX_MEMORY_CHARS);
    assert_eq!(kept.first(), lines.first());
    assert_eq!(kept.len(), 4);
    assert!(trim_memory(vec![]).is_empty());
}

fn templates() -> Vec<String> {
    vec!["성문은 120명이 지킨다.".into(), "조심하게.".into()]
}

#[test]
fn the_response_lines_are_checked_one_by_one_and_a_bad_line_keeps_its_template() {
    let ok = parse_dialogue_lines(
        &templates(),
        r#"{"lines":["성문은 120명이 지키지.","조심하게나."]}"#,
    )
    .unwrap();
    assert_eq!(
        ok,
        vec![
            Some("성문은 120명이 지키지.".into()),
            Some("조심하게나.".into())
        ]
    );
    // 새 숫자가 든 줄만 버려지고 나머지는 쓴다.
    let partial = parse_dialogue_lines(
        &templates(),
        r#"{"lines":["성문은 999명이 지킨다.","조심하게나."]}"#,
    )
    .unwrap();
    assert_eq!(partial, vec![None, Some("조심하게나.".into())]);
}

#[test]
fn a_wrong_line_count_non_json_or_all_bad_lines_is_rejected() {
    assert!(parse_dialogue_lines(&templates(), r#"{"lines":["하나뿐"]}"#).is_err());
    assert!(parse_dialogue_lines(&templates(), "{ 아님").is_err());
    assert!(
        parse_dialogue_lines(&templates(), r#"{"lines":["999명이다.","888명이다."]}"#).is_err()
    );
}

#[test]
fn the_request_caps_output_by_line_count_and_carries_every_line() {
    let request = dialogue_request(&brief());
    assert_eq!(
        request.max_output_tokens,
        Some(200 + THINKING_HEADROOM_TOKENS)
    );
    let user = &request.messages.last().unwrap().content;
    assert!(user.contains("서두르지 마라"));
}
