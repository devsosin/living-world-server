use super::*;

fn brief() -> DialogueBrief {
    DialogueBrief {
        speaker: "교관 하이델".into(),
        role: "class_instructor".into(),
        traits: vec!["엄격함".into()],
        memory: vec!["플레이어와 2번 이야기를 나눴다.".into()],
        text: "모험가인가. 무엇이 궁금한가?".into(),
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
