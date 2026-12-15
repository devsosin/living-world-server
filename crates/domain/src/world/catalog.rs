//! 카탈로그 시드: 표별 시드 파일(`catalog/seed/<table>.json`)의 읽기·정규화와 `StaticWorld` 조립 (design/27).
//! 시드 파일은 행(한 줄 한 객체)을 id 순으로 늘어놓은 JSON 배열이다. 직렬화는 이 모듈의 `canonical_seed` 하나뿐이다.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::constants::{CATALOG_TABLES, STATIC_WORLD_JSON};
use super::errors::WorldError;
use super::types::StaticWorld;

/// 표 이름 → 행 (id 순). `StaticWorld` 의 카탈로그 부분이다.
pub type CatalogRows = BTreeMap<String, Vec<CatalogRow>>;

/// 카탈로그 표 하나의 정의: 이름, 행 ID 가 들어 있는 키, 내장 시드 본문.
#[derive(Debug, Clone, Copy)]
pub struct CatalogTable {
    pub name: &'static str,
    /// 행 ID 를 담은 객체 키 (`drop_tables` 는 종 ID 가 곧 행 ID 다).
    pub id_key: &'static str,
    pub seed: &'static str,
}

/// 시드·DB 의 행 하나: 안정 ID 와 정의 본문(도메인 구조와 같은 모양의 JSON).
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogRow {
    pub id: String,
    pub data: Value,
}

impl StaticWorld {
    /// 카탈로그 행(시드나 DB)과 지도 등 나머지 JSON 으로 월드를 만들어 검증한다.
    /// 나머지 JSON 에 표 이름 키가 있으면 행이 덮어쓴다.
    ///
    /// # Errors
    /// 파싱 실패나 데이터 불일치.
    pub fn from_catalog_rows(
        rest_json: &str,
        rows: &CatalogRows,
    ) -> Result<StaticWorld, WorldError> {
        let mut root: Value = serde_json::from_str(rest_json)?;
        let Value::Object(map) = &mut root else {
            return Err(WorldError::Catalog("나머지 JSON 이 객체가 아니다".into()));
        };
        for table in CATALOG_TABLES {
            let items = rows
                .get(table.name)
                .map(|rows| rows.iter().map(|row| row.data.clone()).collect())
                .unwrap_or_default();
            map.insert(table.name.to_owned(), Value::Array(items));
        }
        StaticWorld::from_json(&root.to_string())
    }
}

/// 내장 시드의 표 목록.
pub fn catalog_tables() -> &'static [CatalogTable] {
    CATALOG_TABLES
}

/// 시드 파일 본문을 행으로 읽는다. ID 가 없거나 중복이면 오류.
///
/// # Errors
/// 배열이 아니거나 행에 ID 문자열이 없을 때, ID 가 겹칠 때.
pub fn parse_seed(table: &CatalogTable, text: &str) -> Result<Vec<CatalogRow>, WorldError> {
    let Value::Array(items) = serde_json::from_str(text)? else {
        return Err(bad(table, "최상위가 배열이 아니다"));
    };
    let mut rows = Vec::with_capacity(items.len());
    for data in items {
        let Some(id) = data.get(table.id_key).and_then(Value::as_str) else {
            return Err(bad(table, "행에 ID 문자열이 없다"));
        };
        rows.push(CatalogRow {
            id: id.to_owned(),
            data,
        });
    }
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    if let Some(pair) = rows.windows(2).find(|pair| pair[0].id == pair[1].id) {
        return Err(WorldError::Duplicate {
            kind: table.name,
            id: pair[0].id.clone(),
        });
    }
    Ok(rows)
}

/// 내장 시드 전체를 읽는다.
///
/// # Errors
/// 시드가 깨졌을 때 (테스트가 막는다).
pub fn seed_rows() -> Result<CatalogRows, WorldError> {
    CATALOG_TABLES
        .iter()
        .map(|table| Ok((table.name.to_owned(), parse_seed(table, table.seed)?)))
        .collect()
}

/// 정규화한 시드 본문: 행은 ID 순, 한 행 한 줄, 객체 키는 (행 최상위는 ID 키 먼저) 사전순, 공백 없음, 끝 줄바꿈.
/// 배열 원소 순서는 의미가 있으므로 그대로 둔다.
pub fn canonical_seed(table: &CatalogTable, rows: &[CatalogRow]) -> String {
    let mut sorted: Vec<&CatalogRow> = rows.iter().collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    if sorted.is_empty() {
        return "[]\n".to_owned();
    }
    let mut out = String::from("[\n");
    for (index, row) in sorted.iter().enumerate() {
        write_row(&mut out, table.id_key, &row.data);
        out.push_str(if index + 1 < sorted.len() {
            ",\n"
        } else {
            "\n"
        });
    }
    out.push_str("]\n");
    out
}

/// 정규화한 값 한 줄 (DB 행 비교·해시용).
pub fn canonical_value(value: &Value) -> String {
    let mut out = String::new();
    write_value(&mut out, value, None);
    out
}

fn write_row(out: &mut String, id_key: &str, data: &Value) {
    write_value(out, data, Some(id_key));
}

fn write_value(out: &mut String, value: &Value, first_key: Option<&str>) {
    match value {
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_value(out, item, None);
            }
            out.push(']');
        }
        Value::Object(map) => write_object(out, map, first_key),
        other => out.push_str(&other.to_string()),
    }
}

fn write_object(out: &mut String, map: &Map<String, Value>, first_key: Option<&str>) {
    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort_by_key(|key| (Some(key.as_str()) != first_key, key.as_str()));
    out.push('{');
    for (index, key) in keys.into_iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&Value::String(key.clone()).to_string());
        out.push(':');
        write_value(out, &map[key], None);
    }
    out.push('}');
}

fn bad(table: &CatalogTable, reason: &str) -> WorldError {
    WorldError::Catalog(format!("{}: {reason}", table.name))
}

/// 내장 시드와 내장 나머지 JSON 으로 만든 월드.
///
/// # Errors
/// 내장 데이터가 깨졌을 때 (테스트가 막는다).
pub fn static_world_from_seed() -> Result<StaticWorld, WorldError> {
    StaticWorld::from_catalog_rows(STATIC_WORLD_JSON, &seed_rows()?)
}

/// 카탈로그 행(DB 에서 읽은 것)과 내장 나머지 JSON 으로 만든 월드.
///
/// # Errors
/// 행이 깨졌거나 나머지 데이터와 맞지 않을 때.
pub fn static_world_from_rows(rows: &CatalogRows) -> Result<StaticWorld, WorldError> {
    StaticWorld::from_catalog_rows(STATIC_WORLD_JSON, rows)
}
