//! 도감 읽기 경로 `GET /api/codex`·`GET /api/codex/{table}` (design/27, SRV-124). 추가 경로이고 `PROTOCOL_VERSION` 은 그대로다.
//! 응답은 **요청한 캐릭터가 발견·조우한 항목만** 담는다 (미발견은 총 개수·실루엣·"???" 도 내려주지 않는다, 질문 142).
//! 응답이 캐릭터마다 다르므로 캐시 키는 `catalog_version` + `codex_rev` 이고 `ETag` 도 이 둘로 만든다.

mod types;

pub use types::{CodexDetail, CodexEntry, CodexIndex, CodexQuery, CodexTable, CodexTableCount};

#[cfg(test)]
mod tests;
