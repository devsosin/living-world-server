//! NPC 기억 (design/08): 관계·사건 **요약**만 담는다. 전체 대화 기록은 쌓지 않는다.
//! AI 대사의 컨텍스트로 쓰이므로 길이에 상한이 있다 (오래된 메모부터 밀려난다). 순수 데이터라 I/O 가 없다.

use serde::{Deserialize, Serialize};

/// 기억하는 메모 수 상한.
pub const MAX_NOTES: usize = 5;
/// 메모 하나의 글자 수 상한.
pub const MAX_NOTE_CHARS: usize = 60;

/// NPC 하나가 플레이어에 대해 기억하는 것.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcMemory {
    /// 대화를 시작한 횟수 (관계의 깊이).
    pub talks: u32,
    /// 사건 요약 메모 (오래된 것부터, 최대 `MAX_NOTES`).
    pub notes: Vec<String>,
}

impl NpcMemory {
    /// 대화 하나를 시작했다.
    pub fn record_talk(&mut self) {
        self.talks = self.talks.saturating_add(1);
    }

    /// 사건 메모를 더한다. 같은 메모는 한 번만, 길면 자르고, 상한을 넘으면 가장 오래된 것을 민다. 빈 메모는 무시한다.
    pub fn note(&mut self, text: &str) {
        let text: String = text.trim().chars().take(MAX_NOTE_CHARS).collect();
        if text.is_empty() || self.notes.contains(&text) {
            return;
        }
        if self.notes.len() == MAX_NOTES {
            self.notes.remove(0);
        }
        self.notes.push(text);
    }

    /// AI 컨텍스트로 넘길 요약 문장들: 관계 한 줄과 메모. 처음 만나는 사이면 비어 있다.
    pub fn summary(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if self.talks > 0 {
            lines.push(format!("플레이어와 {}번 이야기를 나눴다.", self.talks));
        }
        lines.extend(self.notes.iter().cloned());
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_npc_remembers_nothing_and_a_talk_adds_one_relation_line() {
        let mut memory = NpcMemory::default();
        assert!(memory.summary().is_empty());
        memory.record_talk();
        assert_eq!(memory.summary(), vec!["플레이어와 1번 이야기를 나눴다."]);
    }

    #[test]
    fn notes_are_deduplicated_trimmed_and_capped_dropping_the_oldest() {
        let mut memory = NpcMemory::default();
        memory.note("  ");
        memory.note("가");
        memory.note("가");
        assert_eq!(memory.notes, vec!["가"]);
        for n in 0..MAX_NOTES + 2 {
            memory.note(&format!("메모{n}"));
        }
        assert_eq!(memory.notes.len(), MAX_NOTES);
        assert_eq!(memory.notes.first().map(String::as_str), Some("메모2"));
        memory.note(&"나".repeat(MAX_NOTE_CHARS * 2));
        assert_eq!(memory.notes.last().unwrap().chars().count(), MAX_NOTE_CHARS);
    }
}
