use living_world_domain::npc::{NpcPersona, SpeechTone, Talkativeness};

use super::*;
use crate::llm::THINKING_HEADROOM_TOKENS;

fn brief() -> DialogueBrief {
    DialogueBrief {
        speaker: "교관 하이델".into(),
        role: "class_instructor".into(),
        traits: vec!["엄격함".into()],
        persona: None,
        opening: None,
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

fn persona(talkativeness: Talkativeness) -> NpcPersona {
    NpcPersona {
        talkativeness,
        tone: SpeechTone::Honorific,
        tone_note: "붙임성 좋은 표준어 존댓말.".into(),
        habits: vec!["어서 와요! 하고 반긴다".into()],
        facts: vec!["저쪽 자리에 일감을 찾는 용병들이 앉아 있다".into()],
        openings: vec![],
    }
}

fn system_of(brief: &DialogueBrief) -> String {
    let request = dialogue_request(brief);
    request.system.clone().unwrap()
}

#[test]
fn the_prompt_version_is_v4_so_recording_keys_change() {
    assert_eq!(PROMPT_DIALOGUE, "npc-dialogue-v4");
}

#[test]
fn the_persona_data_and_the_common_rules_reach_the_system_prompt() {
    let mut brief = brief();
    brief.persona = Some(persona(Talkativeness::Normal));
    let system = system_of(&brief);
    for part in [
        "한두 문장",
        "지어내지 않는다",
        "숫자는 대사에 있는 그대로",
        "사투리나 다른 말투를 섞지 않는다",
        "존댓말",
        "붙임성 좋은 표준어 존댓말.",
        "어서 와요! 하고 반긴다",
        "일감을 찾는 용병들",
    ] {
        assert!(system.contains(part), "{part}");
    }
    assert!(!system.contains("어쩌구 저쩌구"));
}

#[test]
fn only_a_talkative_npc_gets_the_ramble_rule_and_a_quiet_one_is_told_to_be_brief() {
    let mut brief = brief();
    brief.persona = Some(persona(Talkativeness::High));
    let system = system_of(&brief);
    assert!(system.contains("어쩌구 저쩌구…") && system.contains("뭐 그런 얘기지"));
    assert!(system.contains("중요한 정보는 또렷하게"));
    brief.persona = Some(persona(Talkativeness::Low));
    let system = system_of(&brief);
    assert!(system.contains("한 문장 안팎") && !system.contains("어쩌구 저쩌구"));
}

#[test]
fn without_a_persona_only_the_common_rules_apply_and_the_persona_stays_out_of_the_input_json() {
    let plain = brief();
    let system = system_of(&plain);
    assert!(system.contains("지어내지 않는다") && !system.contains("말해도 되는 배경 사실"));
    let mut with = brief();
    with.persona = Some(persona(Talkativeness::Normal));
    let request = dialogue_request(&with);
    let user = &request.messages.last().unwrap().content;
    assert!(!user.contains("일감을 찾는 용병들"));
    assert_ne!(system_of(&plain), system_of(&with));
}

#[test]
fn a_line_with_a_number_missing_from_the_template_is_rejected_even_with_a_persona() {
    let templates = vec!["계약금은 50골드예요.".to_owned()];
    assert!(parse_dialogue_lines(&templates, r#"{"lines":["계약금은 70골드예요."]}"#).is_err());
    assert!(
        parse_dialogue_lines(
            &templates,
            r#"{"lines":["어쩌구 저쩌구… 계약금은 50골드예요."]}"#
        )
        .is_ok()
    );
}

fn with_openings() -> NpcPersona {
    NpcPersona {
        openings: vec!["어서 와요!".into(), "이쪽으로 앉아요.".into()],
        ..persona(Talkativeness::High)
    }
}

#[test]
fn the_first_call_of_a_conversation_carries_the_opening_and_forbids_repeating_the_previous_one() {
    let mut brief = brief();
    brief.persona = Some(with_openings());
    brief.opening = with_openings().opening_for("gate_innkeeper", 2);
    let opening = brief.opening.clone().unwrap();
    let previous = opening.previous.clone().unwrap();
    let system = system_of(&brief);
    assert!(system.contains(&format!("\"{}\" 의 뜻으로 연다", opening.current)));
    assert!(system.contains(&format!(
        "직전 대화의 첫마디 \"{previous}\" 는 이번에 쓰지 않는다"
    )));
    assert!(system.contains("여러 줄이 같은 말(첫마디·감탄사)로 시작하지 않게"));
    // 입력 JSON 에는 싣지 않는다.
    let request = dialogue_request(&brief);
    let user = &request.messages.last().unwrap().content;
    assert!(!user.contains(&previous));
}

#[test]
fn the_first_conversation_has_no_previous_opening_and_later_calls_carry_none() {
    let mut brief = brief();
    brief.persona = Some(with_openings());
    brief.opening = with_openings().opening_for("gate_innkeeper", 1);
    let system = system_of(&brief);
    assert!(system.contains("의 뜻으로 연다") && !system.contains("직전 대화의 첫마디"));
    brief.opening = None;
    assert!(!system_of(&brief).contains("의 뜻으로 연다"));
}
