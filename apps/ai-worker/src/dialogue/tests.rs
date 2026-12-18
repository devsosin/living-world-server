use std::slice::from_ref;

use living_world_domain::npc::{AffinityBand, START_NODE, Talkativeness};
use living_world_domain::world::static_world;
use living_world_protocol::EventSeq;
use living_world_protocol::{DialogueText, StateVersion};

use super::*;

fn memory() -> DialogueMemory {
    DialogueMemory::new(static_world().unwrap().npcs)
}

fn line(seq: u64, dialogue: &str, npc: &str, source: LineSource) -> WorldEvent {
    WorldEvent {
        seq: EventSeq(seq),
        state_version: StateVersion(seq),
        text: format!("{npc}: 대사"),
        staging: None,
        body: EventBody::DialogueLine {
            dialogue_id: dialogue.to_owned(),
            npc_id: NpcId::new(npc),
            line: DialogueText {
                text: "성문은 내가 지킨다.".to_owned(),
                source,
            },
            choices: vec![],
            ends: false,
            tone: None,
        },
    }
}

#[test]
fn a_first_meeting_has_no_memory_and_the_brief_carries_persona_and_the_template() {
    let memory = memory();
    let brief = memory
        .batch(&[line(1, "dlg_1", "gate_captain", LineSource::Template)])
        .map(|(b, _)| b)
        .unwrap();
    assert_eq!(brief.speaker, "경비 대장 브란");
    assert_eq!(brief.role, "watch");
    assert!(brief.traits.contains(&"과묵함".to_owned()));
    assert!(brief.memory.is_empty());
    assert_eq!(brief.lines, vec!["성문은 내가 지킨다."]);
}

#[test]
fn the_bond_band_adds_one_tone_hint_to_the_traits_and_never_a_number() {
    let memory = memory();
    let mut event = line(1, "dlg_1", "class_instructor", LineSource::Template);
    let plain = memory.batch(from_ref(&event)).map(|(b, _)| b).unwrap();
    if let EventBody::DialogueLine { tone, .. } = &mut event.body {
        *tone = Some(AffinityBand::Trusted);
    }
    let tuned = memory.batch(&[event]).map(|(b, _)| b).unwrap();
    assert_eq!(tuned.traits.len(), plain.traits.len() + 1);
    assert_eq!(
        tuned.traits.last().map(String::as_str),
        Some(AffinityBand::Trusted.tone_hint())
    );
    assert!(
        tuned
            .traits
            .iter()
            .all(|t| !t.chars().any(|c| c.is_ascii_digit()))
    );
}

#[test]
fn talks_are_counted_once_per_dialogue_and_finished_jobs_become_notes() {
    let mut memory = memory();
    for event in [
        line(1, "dlg_1", "gate_captain", LineSource::Template),
        line(2, "dlg_1", "gate_captain", LineSource::Template),
        line(3, "dlg_9", "gate_captain", LineSource::Template),
    ] {
        memory.absorb(&event);
    }
    memory.absorb(&WorldEvent {
        seq: EventSeq(4),
        state_version: StateVersion(4),
        text: String::new(),
        staging: None,
        body: EventBody::NpcEventCompleted {
            event_id: "gate_patrol".into(),
            npc_id: NpcId::new("gate_captain"),
        },
    });
    let brief = memory
        .batch(&[line(5, "dlg_10", "gate_captain", LineSource::Template)])
        .map(|(b, _)| b)
        .unwrap();
    assert_eq!(brief.memory[0], "플레이어와 2번 이야기를 나눴다.");
    assert!(brief.memory[1].contains("gate_patrol"));
    // 다른 NPC 는 이 일을 모른다.
    let other = memory
        .batch(&[line(6, "dlg_11", "gate_innkeeper", LineSource::Template)])
        .map(|(b, _)| b)
        .unwrap();
    assert!(other.memory.is_empty());
}

#[test]
fn ai_lines_unknown_npcs_and_non_dialogue_events_get_no_brief() {
    let memory = memory();
    assert!(
        memory
            .batch(&[line(1, "dlg_1", "gate_captain", LineSource::Ai)])
            .map(|(b, _)| b)
            .is_none()
    );
    assert!(
        memory
            .batch(&[line(1, "dlg_1", "nobody", LineSource::Template)])
            .map(|(b, _)| b)
            .is_none()
    );
    assert!(
        DialogueMemory::default()
            .batch(&[line(1, "dlg_1", "gate_captain", LineSource::Template)])
            .map(|(b, _)| b)
            .is_none()
    );
}

#[tokio::test]
async fn memory_survives_a_restart_through_the_store_and_a_known_dialogue_is_not_counted_twice() {
    use living_world_storage::{MemoryNpcMemory, NpcMemoryStore};

    let store = MemoryNpcMemory::new();
    let mut before = memory();
    assert!(before.unsaved().is_empty());
    before.absorb(&line(1, "dlg_1", "gate_captain", LineSource::Template));
    before.absorb(&WorldEvent {
        seq: EventSeq(2),
        state_version: StateVersion(2),
        text: String::new(),
        staging: None,
        body: EventBody::NpcEventCompleted {
            event_id: "gate_patrol".into(),
            npc_id: NpcId::new("gate_captain"),
        },
    });
    let unsaved = before.unsaved();
    assert_eq!(unsaved.len(), 1);
    store.save_npc_memories("w", &unsaved).await.unwrap();
    before.mark_saved();
    assert!(before.unsaved().is_empty());

    // 재시작: 새 인스턴스가 저장본에서 되살아나고, 이미 센 대화의 다음 줄은 횟수를 올리지 않는다.
    let mut after = memory();
    after.restore(store.npc_memories("w").await.unwrap());
    assert!(after.unsaved().is_empty());
    assert_eq!(
        after.absorb(&line(3, "dlg_1", "gate_captain", LineSource::Template)),
        None
    );
    let brief = after
        .batch(&[line(4, "dlg_2", "gate_captain", LineSource::Template)])
        .map(|(b, _)| b)
        .unwrap();
    assert_eq!(brief.memory[0], "플레이어와 1번 이야기를 나눴다.");
    assert!(brief.memory[1].contains("gate_patrol"));
}

#[test]
fn restore_ignores_npcs_that_are_not_major_and_unsaved_stays_until_marked_saved() {
    let mut memory = memory();
    memory.restore(vec![NpcMemoryRecord {
        npc_id: "nobody".into(),
        talks: 5,
        notes: vec![],
        counted: None,
    }]);
    assert!(memory.is_empty());
    memory.absorb(&line(1, "dlg_1", "gate_captain", LineSource::Template));
    assert_eq!(memory.unsaved().len(), 1);
    assert_eq!(memory.unsaved().len(), 1, "저장하기 전에는 계속 남는다");
    memory.mark_saved();
    memory.mark_all_unsaved();
    assert_eq!(memory.unsaved()[0].talks, 1);
}

#[test]
fn the_quest_options_given_to_the_ai_never_include_hidden_templates() {
    let memory = memory();
    let mut asked = 0;
    for npc in static_world().unwrap().npcs {
        let Some(ask) = memory.quest_ask(&npc.id) else {
            continue;
        };
        asked += 1;
        for option in &ask.brief.options {
            let template = TEMPLATES.iter().find(|t| t.id == option.template_id);
            assert!(
                template.is_some_and(|t| !t.hidden),
                "{}",
                option.template_id
            );
        }
        assert!(
            ask.allowed
                .iter()
                .all(|id| TEMPLATES.iter().any(|t| t.id == id && !t.hidden))
        );
    }
    assert!(asked > 0);
    // 숨은 의뢰만 가진 역할이 있어도 그 역할은 후보가 없어 묻지 않는다: 숨은 템플릿이 실제로 있는지도 확인한다.
    assert!(TEMPLATES.iter().any(|t| t.hidden));
}

#[test]
fn the_brief_carries_the_npc_persona_from_the_catalog() {
    let brief = memory()
        .batch(&[line(1, "dlg_1", "gate_innkeeper", LineSource::Template)])
        .map(|(b, _)| b)
        .unwrap();
    let persona = brief.persona.unwrap();
    assert_eq!(persona.talkativeness, Talkativeness::High);
    assert!(!persona.facts.is_empty());
}

#[test]
fn the_quest_brief_carries_the_same_persona_as_the_dialogue_brief() {
    let memory = memory();
    let mut checked = 0;
    for npc in static_world().unwrap().npcs {
        let Some(ask) = memory.quest_ask(&npc.id) else {
            continue;
        };
        checked += 1;
        assert_eq!(ask.brief.persona, npc.persona, "{:?}", npc.id);
    }
    assert!(checked > 0);
    // 의뢰를 맡기는 NPC 중 성격 데이터가 있는 NPC 가 적어도 하나 있어 위 비교가 비어 있지 않다.
    assert!(
        static_world()
            .unwrap()
            .npcs
            .iter()
            .any(|npc| npc.persona.is_some() && memory.quest_ask(&npc.id).is_some())
    );
}

fn opening_of(memory: &DialogueMemory, dialogue_id: &str, npc: &str) -> Option<String> {
    memory
        .batch(&[line(1, dialogue_id, npc, LineSource::Template)])
        .and_then(|(brief, _)| brief.opening)
        .map(|opening| opening.current)
}

#[test]
fn conversations_get_openings_in_turn_and_the_previous_one_is_never_repeated() {
    let mut memory = memory();
    let mut seen = Vec::new();
    for n in 1..=6 {
        let dialogue_id = format!("dlg_{n}");
        let event = line(n, &dialogue_id, "gate_innkeeper", LineSource::Template);
        let (brief, _) = memory.batch(from_ref(&event)).unwrap();
        let opening = brief.opening.expect("첫 호출에는 첫마디가 있다");
        // 기억에 대화를 센 뒤에 다시 만들어도 같은 대화에는 같은 첫마디다.
        memory.absorb(&event);
        let again = opening_of(&memory, &dialogue_id, "gate_innkeeper").unwrap();
        assert_eq!(again, opening.current, "dlg_{n}");
        if let Some(last) = seen.last() {
            assert_ne!(last, &opening.current);
            assert_eq!(opening.previous.as_ref(), Some(last));
        } else {
            assert!(opening.previous.is_none());
        }
        seen.push(opening.current);
    }
}

#[test]
fn only_the_first_call_of_a_conversation_carries_an_opening() {
    let mut memory = memory();
    let first = line(1, "dlg_1", "gate_innkeeper", LineSource::Template);
    let (_, count) = memory.batch(from_ref(&first)).unwrap();
    memory.absorb(&first);
    memory.count_staged(&first, count);
    // 같은 대화의 뒷줄 호출에는 첫마디 지침이 없다.
    let later = line(2, "dlg_1", "gate_innkeeper", LineSource::Template);
    if let Some((brief, _)) = memory.batch(&[later]) {
        assert!(brief.opening.is_none());
    }
}

#[test]
fn conversations_get_topics_in_turn_from_the_facts_and_the_previous_one_is_never_repeated() {
    let mut memory = memory();
    let mut last: Option<String> = None;
    for n in 1..=8 {
        let event = line(
            n,
            &format!("dlg_{n}"),
            "gate_innkeeper",
            LineSource::Template,
        );
        let (brief, _) = memory.batch(from_ref(&event)).unwrap();
        let topic = brief.topic.expect("첫 호출에는 화제 씨앗이 있다");
        let facts = &brief.persona.as_ref().unwrap().facts;
        assert!(facts.contains(&topic.current), "dlg_{n}");
        assert_eq!(topic.previous, last, "dlg_{n}");
        last = Some(topic.current);
        memory.absorb(&event);
    }
}

#[test]
fn only_the_first_call_of_a_conversation_carries_a_topic_and_every_brief_knows_the_places() {
    let mut memory = memory().with_places(vec!["성문".to_owned()]);
    let first = line(1, "dlg_1", "gate_innkeeper", LineSource::Template);
    let (brief, count) = memory.batch(from_ref(&first)).unwrap();
    assert_eq!(brief.places, vec!["성문".to_owned()]);
    memory.absorb(&first);
    memory.count_staged(&first, count);
    let later = line(2, "dlg_1", "gate_innkeeper", LineSource::Template);
    if let Some((brief, _)) = memory.batch(&[later]) {
        assert!(brief.topic.is_none());
        assert_eq!(brief.places, vec!["성문".to_owned()]);
    }
}

#[test]
fn the_template_greeting_body_rotates_per_conversation_and_only_on_the_first_call() {
    let mut memory = memory();
    let world = static_world().unwrap();
    let marta = world
        .npcs
        .iter()
        .find(|npc| npc.id.0 == "gate_innkeeper")
        .unwrap();
    let bodies = &marta.persona.as_ref().unwrap().greeting_bodies;
    let start = &marta.node(START_NODE).unwrap().text;
    let mut last: Option<String> = None;
    for n in 1..=6 {
        let mut event = line(
            n,
            &format!("dlg_{n}"),
            "gate_innkeeper",
            LineSource::Template,
        );
        set_text(&mut event, start);
        let (brief, count) = memory.batch(from_ref(&event)).unwrap();
        assert!(bodies.contains(&brief.lines[0]), "dlg_{n}");
        assert_ne!(Some(&brief.lines[0]), last.as_ref(), "dlg_{n}");
        last = Some(brief.lines[0].clone());
        memory.absorb(&event);
        memory.count_staged(&event, count);
        // 같은 대화의 뒷줄은 템플릿 그대로다.
        let mut later = line(
            n + 100,
            &format!("dlg_{n}"),
            "gate_innkeeper",
            LineSource::Template,
        );
        set_text(&mut later, "다른 말이다.");
        if let Some((brief, _)) = memory.batch(&[later]) {
            assert_eq!(brief.lines[0], "다른 말이다.");
        }
    }
    // 시작 노드 문구가 아닌 첫 줄(구간 인사 등)과 본문 후보가 없는 NPC 는 그대로다.
    let mut other = line(50, "dlg_x", "gate_innkeeper", LineSource::Template);
    set_text(&mut other, "구간 인사다.");
    assert_eq!(memory.batch(&[other]).unwrap().0.lines[0], "구간 인사다.");
}

/// 대사 이벤트의 템플릿 문구를 바꾼다.
fn set_text(event: &mut WorldEvent, text: &str) {
    if let EventBody::DialogueLine { line, .. } = &mut event.body {
        line.text = text.to_owned();
    }
}
