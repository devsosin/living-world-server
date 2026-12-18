use living_world_domain::npc::{NpcPersona, SpeechTone, Talkativeness};
use living_world_protocol::RejectReason;

use super::*;

fn allowed() -> Vec<String> {
    vec!["patrol_beasts".to_owned()]
}

fn brief() -> QuestBrief {
    QuestBrief {
        speaker: "경비 대장 브란".into(),
        role: "watch".into(),
        traits: vec!["과묵함".into()],
        persona: None,
        memory: vec![],
        options: vec![QuestOptionBrief {
            template_id: "patrol_beasts".into(),
            title: "성문 밖 사냥".into(),
            offer: "전투에서 3번 이기고 오면 수고비 30골드를 주마.".into(),
        }],
    }
}

#[test]
fn a_pick_inside_the_candidates_with_template_numbers_is_accepted() {
    let raw =
        r#"{"template_id": "patrol_beasts", "text": "짐승이 늘었다. 3번만 이기고 오면 30골드다."}"#;
    let pick = parse_quest(&allowed(), raw).unwrap();
    assert_eq!(pick.template_id, "patrol_beasts");
}

#[test]
fn unknown_templates_invented_numbers_and_bad_shapes_are_rejected() {
    let cases = [
        (
            r#"{"template_id": "clear_dungeon", "text": "80골드"}"#,
            RejectReason::UnknownTemplate,
        ),
        (
            r#"{"template_id": "free_gold", "text": "공짜"}"#,
            RejectReason::UnknownTemplate,
        ),
        (
            r#"{"template_id": "patrol_beasts", "text": "300골드를 주마."}"#,
            RejectReason::SchemaInvalid,
        ),
        (
            r#"{"template_id": "patrol_beasts", "text": " "}"#,
            RejectReason::SchemaInvalid,
        ),
        (
            r#"{"template_id": "patrol_beasts", "text": "30골드", "reward": 900}"#,
            RejectReason::SchemaInvalid,
        ),
        ("{ 깨진", RejectReason::SchemaInvalid),
    ];
    for (raw, reason) in cases {
        assert_eq!(parse_quest(&allowed(), raw), Err(reason), "{raw}");
    }
}

#[test]
fn the_request_lists_only_the_candidates_without_any_reward_field() {
    let request = quest_request(&brief());
    assert_eq!(request.prompt_version.as_deref(), Some(PROMPT_QUEST));
    let user = &request.messages.last().unwrap().content;
    assert!(user.contains("patrol_beasts") && user.contains("경비 대장 브란"));
    assert!(!user.contains("reward"));
}

fn persona() -> NpcPersona {
    NpcPersona {
        talkativeness: Talkativeness::Low,
        tone: SpeechTone::Casual,
        tone_note: "~다, ~라 로 끝나는 딱딱한 평어".into(),
        habits: vec!["흠.".into()],
        facts: vec!["성문 경비를 맡고 있다.".into()],
        openings: vec![],
        greeting_bodies: vec![],
    }
}

fn system_of(brief: &QuestBrief) -> String {
    quest_request(brief).system.unwrap_or_default()
}

#[test]
fn the_prompt_carries_the_common_rules_and_the_persona_like_the_dialogue_prompt() {
    let with = QuestBrief {
        persona: Some(persona()),
        ..brief()
    };
    let system = system_of(&with);
    for part in [
        "기본은 짧게",
        "의뢰 문구와 NPC 정보에 없는 사실",
        "숫자는 의뢰 문구에 있는 그대로",
        "한 가지 어조만",
        "말수가 적다",
        "반말·평어",
        "딱딱한 평어",
        "흠.",
        "성문 경비를 맡고 있다.",
    ] {
        assert!(system.contains(part), "{part}\n{system}");
    }
    // 성격 데이터가 없어도 공통 규칙은 들어간다.
    let without = system_of(&brief());
    assert!(without.contains("기본은 짧게") && !without.contains("이 NPC 의 지침"));
}

#[test]
fn the_persona_goes_into_the_prompt_only_and_the_prompt_version_moved() {
    let with = QuestBrief {
        persona: Some(persona()),
        ..brief()
    };
    let request = quest_request(&with);
    let user = &request.messages.last().unwrap().content;
    assert!(!user.contains("persona") && !user.contains("성문 경비를 맡고"));
    assert_eq!(request.prompt_version.as_deref(), Some("npc-quest-v2"));
}
