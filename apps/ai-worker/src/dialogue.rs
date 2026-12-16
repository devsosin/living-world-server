//! NPC 대사 입력 (SRV-70, design/07·08): 새로 기록된 `dialogue_line`(템플릿 대사)에 대해, 주요 NPC 의 성격과 플레이어와의
//! 기억 요약을 담은 요청을 만든다. 기억은 이벤트에서 파생한 **요약**(대화 횟수·끝낸 일)뿐이고 길이 상한이 있다.
//! 주요 NPC = 성격 키워드(`traits`)가 있는 NPC (시드 5명). 이 기억은 프롬프트 컨텍스트일 뿐 권위 있는 상태가 아니라서
//! 프로세스 안에만 두고, 시작할 때 최근 이벤트로 다시 채운다. NPC 가 듣지 못한 일(다른 곳의 사건)은 넣지 않는다.

use std::collections::BTreeMap;

use living_world_ai_client::{DialogueBrief, QuestBrief, QuestOptionBrief, trim_memory};
use living_world_domain::ids::NpcId;
use living_world_domain::npc::{NpcDef, NpcMemory};
use living_world_protocol::{EventBody, LineSource, WorldEvent};
use living_world_rules::quest::TEMPLATES;

use crate::quest::QuestAsk;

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
            role: role_code(npc),
            traits: npc.traits.clone(),
            memory: trim_memory(memory.unwrap_or_default()),
            text: line.text.clone(),
        })
    }

    /// 그 NPC 가 의뢰 템플릿을 맡길 수 있으면 AI 에게 물을 입력 (후보는 역할이 맞는 템플릿 전부: 레벨 같은 조건은 엔진이 제안이 열릴 때 본다).
    pub fn quest_ask(&self, npc_id: &NpcId) -> Option<QuestAsk> {
        let npc = self.npcs.iter().find(|npc| &npc.id == npc_id)?;
        let options: Vec<QuestOptionBrief> = TEMPLATES
            .iter()
            .filter(|template| template.givers.contains(&npc.role))
            .map(|template| QuestOptionBrief {
                template_id: template.id.to_owned(),
                title: template.title.to_owned(),
                offer: template.offer.to_owned(),
            })
            .collect();
        if options.is_empty() {
            return None;
        }
        let memory = self.memories.get(npc_id).map(NpcMemory::summary);
        Some(QuestAsk {
            npc: npc_id.clone(),
            allowed: options.iter().map(|o| o.template_id.clone()).collect(),
            brief: QuestBrief {
                speaker: npc.name.clone(),
                role: role_code(npc),
                traits: npc.traits.clone(),
                memory: trim_memory(memory.unwrap_or_default()),
                options,
            },
        })
    }

    /// 이벤트를 기억에 반영한다: 새 대화는 대화 횟수를, NPC 의 일을 끝내면 메모를 남긴다. 주요 NPC 와 새 대화가 시작되면 그 NPC 를 돌려준다.
    pub fn absorb(&mut self, event: &WorldEvent) -> Option<NpcId> {
        let mut started = None;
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
                    started = Some(npc_id.clone());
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
        started
    }
}

/// NPC 역할의 와이어 코드 (`class_instructor` 등).
fn role_code(npc: &NpcDef) -> String {
    serde_json::to_value(npc.role)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
