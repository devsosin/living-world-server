//! 정적 월드 고정 값.

use super::catalog::CatalogTable;

/// 내장 정적 월드 데이터 중 카탈로그 표를 뺀 나머지 (지도·세력·영토·시작 캐릭터 등, 이름·수치는 모두 가칭이다).
pub const STATIC_WORLD_JSON: &str = include_str!("../../data/static_world.json");

/// 카탈로그 표와 내장 시드 (`catalog/seed/`, design/27). 표 하나 = 파일 하나.
pub const CATALOG_TABLES: &[CatalogTable] = &[
    table(
        "species",
        "id",
        include_str!("../../../../catalog/seed/species.json"),
    ),
    table(
        "items",
        "id",
        include_str!("../../../../catalog/seed/items.json"),
    ),
    table(
        "skills",
        "id",
        include_str!("../../../../catalog/seed/skills.json"),
    ),
    table(
        "drop_tables",
        "species",
        include_str!("../../../../catalog/seed/drop_tables.json"),
    ),
    table(
        "shops",
        "id",
        include_str!("../../../../catalog/seed/shops.json"),
    ),
    table(
        "taverns",
        "id",
        include_str!("../../../../catalog/seed/taverns.json"),
    ),
    table(
        "npcs",
        "id",
        include_str!("../../../../catalog/seed/npcs.json"),
    ),
    table(
        "dungeons",
        "id",
        include_str!("../../../../catalog/seed/dungeons.json"),
    ),
    table(
        "classes",
        "id",
        include_str!("../../../../catalog/seed/classes.json"),
    ),
    table(
        "variant_titles",
        "id",
        include_str!("../../../../catalog/seed/variant_titles.json"),
    ),
    table(
        "variant_traits",
        "id",
        include_str!("../../../../catalog/seed/variant_traits.json"),
    ),
    table(
        "unit_jobs",
        "id",
        include_str!("../../../../catalog/seed/unit_jobs.json"),
    ),
    table(
        "training",
        "id",
        include_str!("../../../../catalog/seed/training.json"),
    ),
    table(
        "training_stages",
        "id",
        include_str!("../../../../catalog/seed/training_stages.json"),
    ),
    table(
        "scenes",
        "id",
        include_str!("../../../../catalog/seed/scenes.json"),
    ),
];

const fn table(name: &'static str, id_key: &'static str, seed: &'static str) -> CatalogTable {
    CatalogTable { name, id_key, seed }
}
