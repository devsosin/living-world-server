//! 도감 발견 기록 (design/27, SRV-129): 캐릭터가 조우·획득·발견한 카탈로그 항목의 ID 집합.
//! **월드·플레이어 상태**이므로 `catalog` 스키마가 아니라 월드 저장본에 `codex` 로 함께 저장된다.
//! 기록은 멱등이고 되돌아가지 않으며, 새 항목이 생길 때만 개정 번호 `rev` 가 오른다.
//! 항목마다 처음 발견한 때의 `rev` 를 남겨 `since` 조회(새로 발견한 것만)를 돕는다.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 발견 기록.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Codex {
    /// 새 항목이 기록될 때마다 +1. 도감 응답의 캐시 키(`codex_rev`)다.
    #[serde(default)]
    rev: u64,
    /// 표 이름 → (발견한 ID → 처음 발견한 때의 `rev`).
    #[serde(default, deserialize_with = "entries_compat")]
    entries: BTreeMap<String, BTreeMap<String, u64>>,
}

impl Codex {
    /// 항목을 기록한다. 새로 기록했으면 `true`.
    pub fn record(&mut self, table: &str, id: &str) -> bool {
        if self.contains(table, id) {
            return false;
        }
        self.rev += 1;
        self.entries
            .entry(table.to_owned())
            .or_default()
            .insert(id.to_owned(), self.rev);
        true
    }

    /// 발견했는가.
    pub fn contains(&self, table: &str, id: &str) -> bool {
        self.discovered_rev(table, id).is_some()
    }

    /// 처음 발견한 때의 개정 번호.
    pub fn discovered_rev(&self, table: &str, id: &str) -> Option<u64> {
        self.entries.get(table)?.get(id).copied()
    }

    /// 표에서 발견한 ID (사전순).
    pub fn ids(&self, table: &str) -> impl Iterator<Item = &str> {
        self.entries
            .get(table)
            .into_iter()
            .flat_map(|ids| ids.keys().map(String::as_str))
    }

    /// 발견한 항목 수.
    pub fn count(&self, table: &str) -> usize {
        self.entries.get(table).map_or(0, BTreeMap::len)
    }

    /// 개정 번호.
    pub fn rev(&self) -> u64 {
        self.rev
    }
}

/// 표 하나의 저장 형식: 개정 번호가 생기기 전(SRV-129)에는 ID 배열이었다.
#[derive(Deserialize)]
#[serde(untagged)]
enum SavedIds {
    Revs(BTreeMap<String, u64>),
    Legacy(Vec<String>),
}

/// 옛 저장본(ID 배열)도 읽는다: 개정 번호는 0 (처음부터 있던 항목)으로 채운다.
fn entries_compat<'de, D>(de: D) -> Result<BTreeMap<String, BTreeMap<String, u64>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let saved = BTreeMap::<String, SavedIds>::deserialize(de)?;
    Ok(saved
        .into_iter()
        .map(|(table, ids)| {
            let ids = match ids {
                SavedIds::Revs(revs) => revs,
                SavedIds::Legacy(ids) => ids.into_iter().map(|id| (id, 0)).collect(),
            };
            (table, ids)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_id_arrays_load_as_rev_zero() {
        let saved = r#"{"rev":2,"entries":{"items":["bone","food_pack"]}}"#;
        let mut codex: Codex = serde_json::from_str(saved).expect("옛 저장본");
        assert_eq!(codex.rev(), 2);
        assert_eq!(codex.discovered_rev("items", "bone"), Some(0));
        assert!(codex.record("items", "worn_sword"));
        assert_eq!(codex.discovered_rev("items", "worn_sword"), Some(3));
    }

    #[test]
    fn current_format_round_trips() {
        let mut codex = Codex::default();
        codex.record("skills", "fireball");
        let json = serde_json::to_string(&codex).expect("직렬화");
        let back: Codex = serde_json::from_str(&json).expect("역직렬화");
        assert_eq!(back, codex);
    }
}
