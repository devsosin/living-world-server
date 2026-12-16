use living_world_domain::world::static_world;
use living_world_protocol::{DialogueText, StateVersion};

use super::*;
use living_world_protocol::EventSeq;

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
        },
    }
}

#[test]
fn a_first_meeting_has_no_memory_and_the_brief_carries_persona_and_the_template() {
    let memory = memory();
    let brief = memory
        .brief(&line(1, "dlg_1", "gate_captain", LineSource::Template))
        .unwrap();
    assert_eq!(brief.speaker, "경비 대장 브란");
    assert_eq!(brief.role, "watch");
    assert!(brief.traits.contains(&"과묵함".to_owned()));
    assert!(brief.memory.is_empty());
    assert_eq!(brief.text, "성문은 내가 지킨다.");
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
        .brief(&line(5, "dlg_10", "gate_captain", LineSource::Template))
        .unwrap();
    assert_eq!(brief.memory[0], "플레이어와 2번 이야기를 나눴다.");
    assert!(brief.memory[1].contains("gate_patrol"));
    // 다른 NPC 는 이 일을 모른다.
    let other = memory
        .brief(&line(6, "dlg_11", "gate_innkeeper", LineSource::Template))
        .unwrap();
    assert!(other.memory.is_empty());
}

#[test]
fn ai_lines_unknown_npcs_and_non_dialogue_events_get_no_brief() {
    let memory = memory();
    assert!(
        memory
            .brief(&line(1, "dlg_1", "gate_captain", LineSource::Ai))
            .is_none()
    );
    assert!(
        memory
            .brief(&line(1, "dlg_1", "nobody", LineSource::Template))
            .is_none()
    );
    assert!(
        DialogueMemory::default()
            .brief(&line(1, "dlg_1", "gate_captain", LineSource::Template))
            .is_none()
    );
}
