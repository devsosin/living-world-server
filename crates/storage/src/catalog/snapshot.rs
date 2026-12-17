//! DB 에서 읽은 카탈로그 한 장: 엔진이 시작 때 한 번 읽어 `StaticWorld` 를 만든다.

use std::collections::BTreeMap;

use living_world_domain::world::{CatalogRow, CatalogRows};

use super::plan::StoredRow;

/// 은퇴해도 월드 저장본이 ID 로 가리키므로 정의를 계속 싣는 표 (아이템 보유·길들인 개체·익힌 스킬·용병 직업).
const KEPT_WHEN_RETIRED: &[&str] = &[
    "species",
    "items",
    "skills",
    "unit_jobs",
    "training",
    "training_stages",
];

/// 적용 뒤 DB 의 카탈로그.
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogSnapshot {
    pub catalog_version: i32,
    pub content_hash: String,
    /// 표 이름 → 저장된 행(은퇴 포함).
    pub tables: BTreeMap<String, Vec<StoredRow>>,
}

impl CatalogSnapshot {
    /// `StaticWorld` 를 만들 행. 은퇴한 행은 `species`·`items`·`skills` 정의만 남기고(기존 저장본의 참조가 풀리게)
    /// 드롭표·상점·주점·던전은 뺀다(새로 쓰지 않는다). 행은 id 순이다.
    pub fn world_rows(&self) -> CatalogRows {
        self.tables
            .iter()
            .map(|(table, rows)| {
                let keep_retired = KEPT_WHEN_RETIRED.contains(&table.as_str());
                let mut kept: Vec<CatalogRow> = rows
                    .iter()
                    .filter(|row| keep_retired || !row.retired)
                    .map(|row| CatalogRow {
                        id: row.id.clone(),
                        data: row.data.clone(),
                    })
                    .collect();
                kept.sort_by(|a, b| a.id.cmp(&b.id));
                (table.clone(), kept)
            })
            .collect()
    }
}
