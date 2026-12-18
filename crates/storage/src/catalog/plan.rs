//! 시드와 저장된 행의 비교 (design/27 "카탈로그 적용").
//! 행은 지우지 않는다: 시드에서 사라진 ID 는 `retire` 로 표시하고, 다시 나타나면 되살린다(`update`).

use std::collections::BTreeMap;

use living_world_domain::world::{CatalogRow, CatalogRows, CatalogTable, canonical_seed};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// `short_hash` 가 쓰는 바이트 수.
const SHORT_HASH_BYTES: usize = 6;

/// 변경 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeOp {
    Insert,
    Update,
    Retire,
}

impl ChangeOp {
    /// `catalog.changes.op` 에 적는 값.
    pub fn as_str(self) -> &'static str {
        match self {
            ChangeOp::Insert => "insert",
            ChangeOp::Update => "update",
            ChangeOp::Retire => "retire",
        }
    }
}

/// 저장된 행 하나.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredRow {
    pub id: String,
    pub data: Value,
    pub version: i32,
    pub retired: bool,
}

/// 적용 때 달라진 행 하나.
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogChange {
    pub table: String,
    pub id: String,
    pub op: ChangeOp,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

/// 적용 결과.
#[derive(Debug, Clone, PartialEq)]
pub struct ApplyReport {
    /// 적용 뒤 이 DB 의 변경 번호 (변경이 없으면 그대로).
    pub catalog_version: i32,
    /// 시드 정규화 해시. 같은 내용이면 DB 가 달라도 같다.
    pub content_hash: String,
    pub changes: Vec<CatalogChange>,
}

/// 시드 정규화 본문 전체의 SHA-256 (16진수).
pub fn content_hash(tables: &[CatalogTable], seed: &CatalogRows) -> String {
    let mut hasher = Sha256::new();
    for table in tables {
        let rows = seed.get(table.name).map_or(&[][..], Vec::as_slice);
        hasher.update(table.name.as_bytes());
        hasher.update(b"\n");
        hasher.update(canonical_seed(table, rows).as_bytes());
    }
    hex(&hasher.finalize())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// 내용 해시 앞 12자리 (6바이트, 16진수): 해시 이름 파일과 버전 표기에 쓴다 (design/30).
pub fn short_hash(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes)[..SHORT_HASH_BYTES])
}

/// 시드와 저장된 행의 차이를 표 순서·ID 순으로 돌려준다.
pub fn plan(
    tables: &[CatalogTable],
    seed: &CatalogRows,
    stored: &BTreeMap<String, Vec<StoredRow>>,
) -> Vec<CatalogChange> {
    let mut changes = Vec::new();
    for table in tables {
        let wanted = seed.get(table.name).map_or(&[][..], Vec::as_slice);
        let have = stored.get(table.name).map_or(&[][..], Vec::as_slice);
        diff_table(table.name, wanted, have, &mut changes);
    }
    changes
}

fn diff_table(name: &str, wanted: &[CatalogRow], have: &[StoredRow], out: &mut Vec<CatalogChange>) {
    let have_by_id: BTreeMap<&str, &StoredRow> =
        have.iter().map(|row| (row.id.as_str(), row)).collect();
    for row in wanted {
        match have_by_id.get(row.id.as_str()) {
            None => out.push(change(
                name,
                &row.id,
                ChangeOp::Insert,
                None,
                Some(&row.data),
            )),
            Some(old) if old.retired || old.data != row.data => out.push(change(
                name,
                &row.id,
                ChangeOp::Update,
                Some(&old.data),
                Some(&row.data),
            )),
            Some(_) => {}
        }
    }
    let wanted_ids: Vec<&str> = wanted.iter().map(|row| row.id.as_str()).collect();
    for old in have_by_id.values() {
        if !old.retired && !wanted_ids.contains(&old.id.as_str()) {
            out.push(change(
                name,
                &old.id,
                ChangeOp::Retire,
                Some(&old.data),
                None,
            ));
        }
    }
}

fn change(
    table: &str,
    id: &str,
    op: ChangeOp,
    before: Option<&Value>,
    after: Option<&Value>,
) -> CatalogChange {
    CatalogChange {
        table: table.to_owned(),
        id: id.to_owned(),
        op,
        before: before.cloned(),
        after: after.cloned(),
    }
}
