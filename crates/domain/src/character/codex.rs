//! 도감 발견 기록 (design/27, SRV-129): 캐릭터가 조우·획득·발견한 카탈로그 항목의 ID 집합.
//! **월드·플레이어 상태**이므로 `catalog` 스키마가 아니라 월드 저장본에 `codex` 로 함께 저장된다.
//! 기록은 멱등이고 되돌아가지 않으며, 새 항목이 생길 때만 개정 번호 `rev` 가 오른다.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// 발견 기록.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Codex {
    /// 새 항목이 기록될 때마다 +1. 도감 응답의 캐시 키(`codex_rev`)다.
    #[serde(default)]
    rev: u64,
    /// 표 이름 → 발견한 ID.
    #[serde(default)]
    entries: BTreeMap<String, BTreeSet<String>>,
}

impl Codex {
    /// 항목을 기록한다. 새로 기록했으면 `true`.
    pub fn record(&mut self, table: &str, id: &str) -> bool {
        let added = self
            .entries
            .entry(table.to_owned())
            .or_default()
            .insert(id.to_owned());
        if added {
            self.rev += 1;
        }
        added
    }

    /// 발견했는가.
    pub fn contains(&self, table: &str, id: &str) -> bool {
        self.entries.get(table).is_some_and(|ids| ids.contains(id))
    }

    /// 표에서 발견한 ID (사전순).
    pub fn ids(&self, table: &str) -> impl Iterator<Item = &str> {
        self.entries
            .get(table)
            .into_iter()
            .flat_map(|ids| ids.iter().map(String::as_str))
    }

    /// 발견한 항목 수.
    pub fn count(&self, table: &str) -> usize {
        self.entries.get(table).map_or(0, BTreeSet::len)
    }

    /// 개정 번호.
    pub fn rev(&self) -> u64 {
        self.rev
    }
}
