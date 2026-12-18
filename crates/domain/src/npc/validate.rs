//! NPC 정의의 내부 일관성 검사 (장소·세력·직업 참조는 `world::validate` 가 본다).

use std::collections::HashSet;

use super::def::{NpcDef, START_NODE};

impl NpcDef {
    /// 이름·대화 트리가 올바른지 본다: 시작 노드, ID 중복, 비어 있는 문구, 없는 다음 노드.
    ///
    /// # Errors
    /// 처음 발견한 문제를 설명하는 문장.
    pub fn validate_dialogue(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err(format!("{}: 이름이 비어 있다", self.id.0));
        }
        if self.node(START_NODE).is_none() {
            return Err(format!("{}: 시작 노드 {START_NODE} 가 없다", self.id.0));
        }
        if let Some(persona) = &self.persona {
            persona
                .validate()
                .map_err(|reason| format!("{}: 성격 데이터 {reason}", self.id.0))?;
        }
        let mut node_ids = HashSet::new();
        for node in &self.dialogue {
            if !node_ids.insert(node.id.as_str()) {
                return Err(format!("{}: 노드 ID 중복 {}", self.id.0, node.id));
            }
            if node.text.trim().is_empty() {
                return Err(format!(
                    "{}: 노드 {} 의 대사가 비어 있다",
                    self.id.0, node.id
                ));
            }
        }
        let mut bands = HashSet::new();
        for greeting in &self.greetings {
            if greeting.text.trim().is_empty() || !bands.insert(greeting.band) {
                return Err(format!(
                    "{}: 인사 대사가 비었거나 구간이 겹친다 ({:?})",
                    self.id.0, greeting.band
                ));
            }
        }
        for node in &self.dialogue {
            let mut choice_ids = HashSet::new();
            for choice in &node.choices {
                if !choice_ids.insert(choice.id.as_str()) {
                    return Err(format!(
                        "{}: 노드 {} 의 선택지 ID 중복 {}",
                        self.id.0, node.id, choice.id
                    ));
                }
                if choice.label.trim().is_empty() {
                    return Err(format!(
                        "{}: 선택지 {}/{} 의 문구가 비어 있다",
                        self.id.0, node.id, choice.id
                    ));
                }
                if let Some(next) = &choice.next
                    && !node_ids.contains(next.as_str())
                {
                    return Err(format!(
                        "{}: 선택지 {}/{} 의 다음 노드 {next} 가 없다",
                        self.id.0, node.id, choice.id
                    ));
                }
            }
        }
        Ok(())
    }
}
