//! NPC 대사 입력 (SRV-70, design/07·08): 새로 기록된 `dialogue_line`(템플릿 대사)에 대해, 주요 NPC 의 성격과 플레이어와의
//! 기억 요약을 담은 요청을 만든다. 기억은 이벤트에서 파생한 **요약**(대화 횟수·끝낸 일)뿐이고 길이 상한이 있다.
//! 주요 NPC = 성격 키워드(`traits`)가 있는 NPC (시드 5명). 이 기억은 프롬프트 컨텍스트일 뿐 권위 있는 상태가 아니라서
//! 별도 표(`ai_npc_memory`)에 바뀔 때마다 저장하고 시작할 때 되살린다(저장본이 없으면 최근 이벤트로 채운다, SRV-349). NPC 가 듣지 못한 일(다른 곳의 사건)은 넣지 않는다.

use std::collections::{BTreeMap, BTreeSet};

use living_world_ai_client::{
    DialogueBrief, MAX_DIALOGUE_LINES, QuestBrief, QuestOptionBrief, trim_memory,
};
use living_world_domain::ids::NpcId;
use living_world_domain::npc::{NpcDef, NpcMemory, Opening, START_NODE, Topic};
use living_world_protocol::{EventBody, LineSource, WorldEvent};
use living_world_rules::quest::TEMPLATES;
use living_world_storage::NpcMemoryRecord;

use crate::quest::QuestAsk;

/// 주요 NPC 의 정의와 플레이어에 대한 기억.
#[derive(Debug, Default)]
pub struct DialogueMemory {
    npcs: Vec<NpcDef>,
    memories: BTreeMap<NpcId, NpcMemory>,
    /// NPC 별로 마지막에 센 대화 ID (같은 대화의 줄마다 대화 횟수를 올리지 않는다).
    counted: BTreeMap<NpcId, String>,
    /// 마지막 저장 뒤에 바뀐 NPC (저장이 성공하면 비운다).
    dirty: BTreeSet<NpcId>,
    /// NPC 별로 AI 가 다시 말하기로 한 줄 수 `(대화 ID, 줄 수)` (한 대화의 상한을 지키려고, 메모리에만 둔다).
    staged: BTreeMap<NpcId, (String, usize)>,
    /// 월드의 장소 이름들 (AI 대사가 말해도 되는 글 밖의 장소를 말했는지 가르는 데 쓴다).
    places: Vec<String>,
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

    /// 월드의 장소 이름들을 알려 준다 (AI 대사의 장소 검사).
    pub fn with_places(mut self, places: Vec<String>) -> DialogueMemory {
        self.places = places;
        self
    }

    /// `events[0]` 가 AI 대사를 받을 템플릿 대사이면 그 입력과, 한 번에 묶은 줄 수(바로 이어지는 같은 NPC·같은 대화의 템플릿 줄 포함).
    /// 한 대화에서 AI 가 다시 말하는 줄은 `MAX_DIALOGUE_LINES` 까지이고 그 뒤 줄은 템플릿 대사로 둔다 (SRV-348: 줄마다 부르지 않는다).
    /// 주요 NPC 가 아니거나 AI 대사이거나 상한이 찼으면 `None`. 기억은 이 대화를 세기 **전** 것이다 (첫 만남이면 비어 있다).
    pub fn batch(&self, events: &[WorldEvent]) -> Option<(DialogueBrief, usize)> {
        let (first, rest) = events.split_first()?;
        let EventBody::DialogueLine {
            dialogue_id,
            npc_id,
            line,
            tone,
            ..
        } = &first.body
        else {
            return None;
        };
        if line.source != LineSource::Template {
            return None;
        }
        let npc = self.npcs.iter().find(|npc| &npc.id == npc_id)?;
        let used = self.staged_lines(npc_id, dialogue_id);
        let room = MAX_DIALOGUE_LINES.saturating_sub(used);
        if room == 0 {
            return None;
        }
        let first = (used == 0)
            .then(|| self.greeting_body_of(npc, dialogue_id, &line.text))
            .flatten()
            .unwrap_or_else(|| line.text.clone());
        let mut lines = vec![first];
        for event in rest.iter().take(room - 1) {
            match &event.body {
                EventBody::DialogueLine {
                    dialogue_id: id,
                    npc_id: other,
                    line,
                    ..
                } if id == dialogue_id
                    && other == npc_id
                    && line.source == LineSource::Template =>
                {
                    lines.push(line.text.clone());
                }
                _ => break,
            }
        }
        let count = lines.len();
        let memory = self.memories.get(npc_id).map(NpcMemory::summary);
        let brief = DialogueBrief {
            speaker: npc.name.clone(),
            role: role_code(npc),
            persona: npc.persona.clone(),
            opening: (used == 0)
                .then(|| self.opening_of(npc, dialogue_id))
                .flatten(),
            topic: (used == 0)
                .then(|| self.topic_of(npc, dialogue_id))
                .flatten(),
            places: self.places.clone(),
            // 호감도 구간의 말투 힌트는 성격 키워드 뒤에 한 줄로 붙는다 (값은 없고 거리감만, design/35 D-155 B).
            traits: npc
                .traits
                .iter()
                .cloned()
                .chain(tone.map(|band| band.tone_hint().to_owned()))
                .collect(),
            memory: trim_memory(memory.unwrap_or_default()),
            lines,
        };
        Some((brief, count))
    }

    /// 이 대화의 첫마디 후보와 직전 대화의 첫마디 (SRV-499). 몇 번째 대화인지는 기억의 대화 횟수에서 정해서, 같은 NPC·같은 플레이어의 연속한 대화는 서로 다른 첫마디를 받고 다시 시작해도 같은 결과다.
    fn opening_of(&self, npc: &NpcDef, dialogue_id: &str) -> Option<Opening> {
        let persona = npc.persona.as_ref()?;
        persona.opening_for(&npc.id.0, self.ordinal_of(npc, dialogue_id))
    }

    /// 첫 줄이 시작 노드 문구 그대로(= 호감도 구간 인사가 아님)이고 NPC 에게 인사 본문 후보가 있으면, 이 대화 순번의 본문 (AI 에게 주는 템플릿 첫 줄을 돌린다).
    fn greeting_body_of(&self, npc: &NpcDef, dialogue_id: &str, text: &str) -> Option<String> {
        let persona = npc.persona.as_ref()?;
        (npc.node(START_NODE)?.text == text).then_some(())?;
        persona
            .body_for(&npc.id.0, self.ordinal_of(npc, dialogue_id))
            .map(|body| body.current)
    }

    /// 이 대화의 화제 씨앗과 직전 대화의 화제 (첫마디와 같은 대화 순번을 쓴다).
    fn topic_of(&self, npc: &NpcDef, dialogue_id: &str) -> Option<Topic> {
        let persona = npc.persona.as_ref()?;
        persona.topic_for(&npc.id.0, self.ordinal_of(npc, dialogue_id))
    }

    /// 이 대화가 그 NPC 와의 몇 번째 대화인가 (1부터).
    fn ordinal_of(&self, npc: &NpcDef, dialogue_id: &str) -> u32 {
        let talks = self.memories.get(&npc.id).map_or(0, |memory| memory.talks);
        let counted = self
            .counted
            .get(&npc.id)
            .is_some_and(|id| id == dialogue_id);
        let ordinal = if counted {
            talks
        } else {
            talks.saturating_add(1)
        };
        ordinal.max(1)
    }

    /// `batch` 로 AI 에게 보낸 줄 수를 그 대화의 상한에 센다 (실제로 부르기로 한 뒤에만).
    pub fn count_staged(&mut self, first: &WorldEvent, count: usize) {
        if let EventBody::DialogueLine {
            dialogue_id,
            npc_id,
            ..
        } = &first.body
        {
            let used = self.staged_lines(npc_id, dialogue_id);
            self.staged
                .insert(npc_id.clone(), (dialogue_id.clone(), used + count));
        }
    }

    /// 이 대화에서 이미 AI 에게 보낸 줄 수.
    fn staged_lines(&self, npc_id: &NpcId, dialogue_id: &str) -> usize {
        match self.staged.get(npc_id) {
            Some((id, used)) if id == dialogue_id => *used,
            _ => 0,
        }
    }

    /// 그 NPC 가 의뢰 템플릿을 맡길 수 있으면 AI 에게 물을 입력 (후보는 역할이 맞고 숨은 의뢰가 아닌 템플릿: 숨은 템플릿 ID 는 AI 입력에 싣지 않는다, D-167 D). 레벨 같은 조건은 엔진이 제안이 열릴 때 본다.
    pub fn quest_ask(&self, npc_id: &NpcId) -> Option<QuestAsk> {
        let npc = self.npcs.iter().find(|npc| &npc.id == npc_id)?;
        let options: Vec<QuestOptionBrief> = TEMPLATES
            .iter()
            .filter(|template| !template.hidden && template.givers.contains(&npc.role))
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
                persona: npc.persona.clone(),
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
                    self.dirty.insert(npc_id.clone());
                }
            }
            EventBody::NpcEventCompleted { event_id, npc_id } => {
                self.memories
                    .entry(npc_id.clone())
                    .or_default()
                    .note(&format!("플레이어가 '{event_id}' 일을 마쳤다."));
                self.dirty.insert(npc_id.clone());
            }
            _ => {}
        }
        started
    }

    /// 저장해 둔 기억을 되살린다 (주요 NPC 만, 저장된 값이 있는 NPC 는 덮어쓴다). 되살린 것은 바뀐 것으로 치지 않는다.
    pub fn restore(&mut self, records: Vec<NpcMemoryRecord>) {
        for record in records {
            let id = NpcId::new(&record.npc_id);
            if !self.npcs.iter().any(|npc| npc.id == id) {
                continue;
            }
            if let Some(counted) = record.counted {
                self.counted.insert(id.clone(), counted);
            }
            self.memories.insert(
                id,
                NpcMemory {
                    talks: record.talks,
                    notes: record.notes,
                },
            );
        }
    }

    /// 마지막 저장 뒤에 바뀐 NPC 들의 저장본. 저장에 성공하면 `mark_saved` 로 비운다 (실패하면 다음에 다시 낸다).
    pub fn unsaved(&self) -> Vec<NpcMemoryRecord> {
        self.dirty.iter().map(|id| self.record(id)).collect()
    }

    /// 기억이 하나라도 있나 (시작할 때 저장본이 비었는지 가릴 때 쓴다).
    pub fn is_empty(&self) -> bool {
        self.memories.is_empty()
    }

    /// 지금 가진 기억 전부를 저장 대상으로 표시한다 (이벤트로 처음 채운 기억을 저장할 때).
    pub fn mark_all_unsaved(&mut self) {
        self.dirty.extend(self.memories.keys().cloned());
    }

    /// `unsaved()` 로 받은 것을 저장했다.
    pub fn mark_saved(&mut self) {
        self.dirty.clear();
    }

    fn record(&self, id: &NpcId) -> NpcMemoryRecord {
        let memory = self.memories.get(id).cloned().unwrap_or_default();
        NpcMemoryRecord {
            npc_id: id.0.clone(),
            talks: memory.talks,
            notes: memory.notes,
            counted: self.counted.get(id).cloned(),
        }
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
