use std::slice::from_ref;

use living_world_domain::npc::{AffinityBand, Talkativeness};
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
