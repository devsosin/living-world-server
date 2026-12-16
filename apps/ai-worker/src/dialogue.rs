//! NPC 대사 입력 (SRV-70, design/07·08): 새로 기록된 `dialogue_line`(템플릿 대사)에 대해, 주요 NPC 의 성격과 플레이어와의
//! 기억 요약을 담은 요청을 만든다. 기억은 이벤트에서 파생한 **요약**(대화 횟수·끝낸 일)뿐이고 길이 상한이 있다.
//! 주요 NPC = 성격 키워드(`traits`)가 있는 NPC (시드 5명). 이 기억은 프롬프트 컨텍스트일 뿐 권위 있는 상태가 아니라서
//! 프로세스 안에만 두고, 시작할 때 최근 이벤트로 다시 채운다. NPC 가 듣지 못한 일(다른 곳의 사건)은 넣지 않는다.

use std::collections::BTreeMap;

use living_world_ai_client::{DialogueBrief, trim_memory};
use living_world_domain::ids::NpcId;
use living_world_domain::npc::{NpcDef, NpcMemory};
use living_world_protocol::{EventBody, LineSource, WorldEvent};

/// 주요 NPC 의 정의와 플레이어에 대한 기억.
#[derive(Debug, Default)]
pub struct DialogueMemory {
    npcs: Vec<NpcDef>,
    memories: BTreeMap<NpcId, NpcMemory>,
    /// NPC 별로 마지막에 센 대화 ID (같은 대화의 줄마다 대화 횟수를 올리지 않는다).
    counted: BTreeMap<NpcId, String>,
}

impl DialogueMemory {
    /// 주요 NPC(성격 키워드가 있는 NPC)만 다룬다.
    pub fn new(npcs: Vec<NpcDef>) -> DialogueMemory {
        DialogueMemory {
            npcs: npcs
                .into_iter()
                .filter(|npc| !npc.traits.is_empty())
                .collect(),
            ..DialogueMemory::default()
        }
    }

    /// 이 이벤트가 AI 대사를 받을 템플릿 대사이면 그 입력. 주요 NPC 가 아니거나 이미 AI 대사면 `None`.
    /// 기억은 이 대화를 세기 **전** 것이다 (첫 만남이면 비어 있다).
    pub fn brief(&self, event: &WorldEvent) -> Option<DialogueBrief> {
        let EventBody::DialogueLine { npc_id, line, .. } = &event.body else {
            return None;
        };
        if line.source != LineSource::Template {
            return None;
        }
        let npc = self.npcs.iter().find(|npc| &npc.id == npc_id)?;
        let memory = self.memories.get(npc_id).map(NpcMemory::summary);
        Some(DialogueBrief {
            speaker: npc.name.clone(),
            role: serde_json::to_value(npc.role)
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
                .unwrap_or_default(),
            traits: npc.traits.clone(),
            memory: trim_memory(memory.unwrap_or_default()),
            text: line.text.clone(),
        })
    }

    /// 이벤트를 기억에 반영한다: 새 대화는 대화 횟수를, NPC 의 일을 끝내면 메모를 남긴다.
    pub fn absorb(&mut self, event: &WorldEvent) {
        match &event.body {
            EventBody::DialogueLine {
                dialogue_id,
                npc_id,
                ..
            } if self.npcs.iter().any(|npc| &npc.id == npc_id) => {
                if self.counted.get(npc_id) != Some(dialogue_id) {
                    self.counted.insert(npc_id.clone(), dialogue_id.clone());
                    self.memories
                        .entry(npc_id.clone())
                        .or_default()
                        .record_talk();
                }
            }
            EventBody::NpcEventCompleted { event_id, npc_id } => {
                self.memories
                    .entry(npc_id.clone())
                    .or_default()
                    .note(&format!("플레이어가 '{event_id}' 일을 마쳤다."));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
