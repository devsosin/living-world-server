//! 도감 읽기 (design/27, SRV-124): 메모리의 카탈로그와 캐릭터의 발견 기록을 교집합해 응답을 만든다.
//! 요청마다 DB 를 읽지 않는다. 미발견 항목은 이름도 개수도 담지 않는다. 능력치·보상·직업 요건·던전 방 구성은 싣지 않는다.

use living_world_domain::character::{Codex, codex_table};
use living_world_protocol::{
    CodexDetail, CodexEntry, CodexIndex, CodexTable, CodexTableCount, ItemDef,
};

use super::skills::skill_def;
use crate::world::types::WorldState;

/// 도감이 지원하는 표 (응답 순서).
const TABLES: [&str; 4] = [
    codex_table::SPECIES,
    codex_table::ITEMS,
    codex_table::SKILLS,
    codex_table::DUNGEONS,
];

/// `GET /api/codex`.
pub(in crate::world) fn index(state: &WorldState) -> CodexIndex {
    CodexIndex {
        catalog_version: state.catalog.version,
        codex_rev: state.codex.rev(),
        tables: TABLES
            .iter()
            .map(|table| CodexTableCount {
                table: (*table).to_owned(),
                count: u32::try_from(visible(state, table).len()).unwrap_or(u32::MAX),
            })
            .collect(),
    }
}

/// `GET /api/codex/{table}`: 모르는 표면 `None`. `since` 가 있으면 그 `codex_rev` 뒤에 발견한 항목만.
pub(in crate::world) fn table(
    state: &WorldState,
    table: &str,
    since: Option<u64>,
) -> Option<CodexTable> {
    let name = TABLES.iter().find(|name| **name == table)?;
    let mut entries = visible(state, name);
    entries.retain(|entry| since.is_none_or(|since| entry.discovered_rev > since));
    Some(CodexTable {
        table: (*name).to_owned(),
        catalog_version: state.catalog.version,
        codex_rev: state.codex.rev(),
        entries,
    })
}

/// 발견한 행만 (id 순). 발견 기록에만 있고 카탈로그에 없는 ID(없어진 정의)는 건너뛴다.
fn visible(state: &WorldState, table: &str) -> Vec<CodexEntry> {
    let codex = &state.codex;
    let mut entries: Vec<CodexEntry> = match table {
        codex_table::SPECIES => state
            .catalog
            .species
            .iter()
            .filter_map(|def| {
                entry(codex, table, &def.id.0, &def.name, || {
                    CodexDetail::Species {
                        capturable: def.capturable,
                    }
                })
            })
            .collect(),
        codex_table::ITEMS => state
            .catalog
            .items
            .iter()
            .filter_map(|def| {
                entry(codex, table, &def.id.0, &def.name, || CodexDetail::Item {
                    def: ItemDef::from(def),
                })
            })
            .collect(),
        codex_table::SKILLS => state
            .catalog
            .skills
            .iter()
            .filter_map(|def| {
                let mastery = state
                    .character
                    .skill_progress
                    .iter()
                    .find(|progress| progress.skill == def.id)
                    .map_or(1, |progress| progress.mastery());
                entry(codex, table, &def.id.0, &def.name, || CodexDetail::Skill {
                    def: skill_def(def, mastery),
                })
            })
            .collect(),
        codex_table::DUNGEONS => state
            .catalog
            .dungeons
            .iter()
            .filter_map(|def| {
                entry(codex, table, &def.id.0, &def.name, || {
                    CodexDetail::Dungeon {
                        recommended_level: def.recommended_level,
                    }
                })
            })
            .collect(),
        _ => Vec::new(),
    };
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    entries
}

fn entry(
    codex: &Codex,
    table: &str,
    id: &str,
    name: &str,
    detail: impl FnOnce() -> CodexDetail,
) -> Option<CodexEntry> {
    let discovered_rev = codex.discovered_rev(table, id)?;
    Some(CodexEntry {
        id: id.to_owned(),
        name: name.to_owned(),
        discovered_rev,
        detail: detail(),
    })
}
