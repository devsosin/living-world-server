//! 도감 응답 타입.

use serde::{Deserialize, Serialize};

use crate::growth::SkillDef;
use crate::item::ItemDef;

/// `GET /api/codex`: 표별 **발견한** 항목 수와 캐시 키.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodexIndex {
    /// 이 서버 DB 카탈로그의 변경 번호 (시드만 쓰는 메모리 모드는 0). 바뀌면 정의가 달라졌을 수 있다.
    pub catalog_version: u32,
    /// 발견 기록 개정 번호. 새 항목을 발견할 때마다 오른다 (스냅샷 `codex_rev` 와 같다).
    pub codex_rev: u64,
    /// 지원하는 표 전부. `count` 는 발견한 수이며 0 일 수 있다.
    pub tables: Vec<CodexTableCount>,
}

/// 표 하나의 발견 수.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodexTableCount {
    pub table: String,
    pub count: u32,
}

/// `GET /api/codex/{table}`: 발견한 행 목록 (id 순).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CodexTable {
    pub table: String,
    pub catalog_version: u32,
    pub codex_rev: u64,
    pub entries: Vec<CodexEntry>,
}

/// 도감 행 하나.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CodexEntry {
    /// 서버 ID (이미지 파일명은 이 ID 로 찾는다, design/25).
    pub id: String,
    pub name: String,
    /// 처음 발견했을 때의 `codex_rev`. `?since=<rev>` 는 이보다 큰 항목만 돌려준다.
    pub discovered_rev: u64,
    /// 표별 상세. `table` 필드가 어느 변형인지 알려 준다.
    #[serde(flatten)]
    pub detail: CodexDetail,
}

/// 표별 상세. 서버 밸런스 수치(능력치·보상·직업 요건·던전 방 구성)는 싣지 않는다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "table", rename_all = "snake_case")]
pub enum CodexDetail {
    Species { capturable: bool },
    Item { def: ItemDef },
    Skill { def: SkillDef },
    Class { advanced: bool },
    Dungeon { recommended_level: u32 },
}

/// `GET /api/codex/{table}` 의 쿼리.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodexQuery {
    /// 이 `codex_rev` 이후에 발견한 항목만 (생략하면 전부).
    #[serde(default)]
    pub since: Option<u64>,
}
