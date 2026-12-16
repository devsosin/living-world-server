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
