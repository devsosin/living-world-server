//! 아이템 카탈로그 번들 (design/30 2절): 표시용 정의를 해시 이름 파일 하나로 묶는다.
//!
//! 내용이 같으면 해시도 같다 (정규화 JSON = 필드 순서가 고정된 `ItemDef` 목록, 아이템 ID 순).
//! 번들 값은 표시용 사본이다 — 착용·가격·사용 판정은 계속 서버가 계산한다.

use std::fmt::Write;

use axum::body::Bytes;
use living_world_domain::item::Item;
use living_world_protocol::{CatalogIndex, ItemDef, PROTOCOL_VERSION};
use living_world_rules::battle::constants::RULE_VERSION;
use serde::Serialize;
use sha2::{Digest, Sha256};

/// 해시 앞에서 쓰는 바이트 수 (16진수 12자리).
const HASH_BYTES: usize = 6;

/// 번들 본문: 아이템 정의 목록.
#[derive(Serialize)]
struct Body<'a> {
    items: &'a [ItemDef],
}

/// 만들어 둔 번들: 버전, 파일 이름, 본문과 인덱스 바이트.
#[derive(Debug, Clone)]
pub struct ItemBundle {
    version: String,
    file_name: String,
    body: Bytes,
    index: Bytes,
}

impl ItemBundle {
    /// 아이템 정의에서 번들을 만든다 (ID 순으로 정렬해 해시가 입력 순서에 흔들리지 않게 한다).
    pub fn build(items: &[Item]) -> ItemBundle {
        let mut defs: Vec<ItemDef> = items.iter().map(ItemDef::from).collect();
        defs.sort_by(|a, b| a.id.cmp(&b.id));
        let body = serde_json::to_vec(&Body { items: &defs }).unwrap_or_default();
        let version = short_hash(&body);
        let file_name = format!("items.{version}.json");
        let index = CatalogIndex {
            catalog_version: version.clone(),
            items: file_name.clone(),
            protocol_version: PROTOCOL_VERSION,
            rule_version: RULE_VERSION,
        };
        ItemBundle {
            version,
            file_name,
            body: Bytes::from(body),
            index: Bytes::from(serde_json::to_vec(&index).unwrap_or_default()),
        }
    }

    /// 번들 내용 해시 12자리 (스냅샷 `catalog_version`).
    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub fn body(&self) -> &Bytes {
        &self.body
    }

    pub fn index(&self) -> &Bytes {
        &self.index
    }
}

/// SHA-256 앞 12자리 (16진수).
fn short_hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .take(HASH_BYTES)
        .fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

#[cfg(test)]
mod tests;
