//! 카탈로그 번들 인덱스 (design/30 2·4절): `GET /catalog/index.json` 본문.

use serde::{Deserialize, Serialize};

/// 번들 인덱스. 클라이언트는 이 값으로 해시 이름 파일(`GET /catalog/<items>`)을 받는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogIndex {
    /// 번들 내용 해시(정규화 JSON sha256 앞 12자리). 스냅샷 `catalog_version` 과 같은 값이다.
    pub catalog_version: String,
    /// 아이템 번들 파일 이름 (`items.<해시>.json`).
    pub items: String,
    pub protocol_version: u32,
    /// 참고용. 번들 내용이 같으면 전투 규칙이 바뀌어도 `catalog_version` 은 그대로다.
    pub rule_version: u32,
}
