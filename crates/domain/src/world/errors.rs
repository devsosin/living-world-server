//! 정적 월드 로딩·검증 오류.

use thiserror::Error;

use crate::faction::FactionError;
use crate::item::ItemDataError;
use crate::map::MapError;
use crate::territory::TerritoryError;

/// 정적 월드 로딩·검증 실패.
#[derive(Debug, Error)]
pub enum WorldError {
    #[error("카탈로그 시드가 올바르지 않다: {0}")]
    Catalog(String),
    #[error("정적 월드 JSON 을 읽을 수 없다: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("지도 검증 실패: {0}")]
    Map(#[from] MapError),
    #[error("{kind} ID 중복: {id}")]
    Duplicate { kind: &'static str, id: String },
    #[error("존재하지 않는 {kind} 참조: {id}")]
    UnknownReference { kind: &'static str, id: String },
    #[error("시작 캐릭터가 올바르지 않다: {0}")]
    InvalidCharacter(&'static str),
    #[error("아이템 정의가 올바르지 않다: {0}")]
    InvalidItem(#[from] ItemDataError),
    #[error("세력 자원이 올바르지 않다 ({faction}): {source}")]
    Faction {
        faction: String,
        source: FactionError,
    },
    #[error("영토가 올바르지 않다 ({region}): {source}")]
    Territory {
        region: String,
        source: TerritoryError,
    },
    #[error("지역 {0} 의 영토가 없다")]
    MissingTerritory(String),
    #[error("배회 개체가 올바르지 않다: {0}")]
    InvalidRoamer(&'static str),
    #[error("드롭 테이블이 올바르지 않다: {0}")]
    InvalidDrops(String),
    #[error("직업 정의가 올바르지 않다: {0}")]
    InvalidClass(String),
    #[error("상점 데이터가 올바르지 않다: {0}")]
    InvalidShop(String),
    #[error("주점 데이터가 올바르지 않다: {0}")]
    InvalidTavern(String),
    #[error("유닛 직업 표가 올바르지 않다: {0}")]
    InvalidUnitJob(String),
    #[error("수련 활동표가 올바르지 않다: {0}")]
    InvalidTraining(String),
    #[error("장면 표가 올바르지 않다: {0}")]
    InvalidScene(String),
    #[error("NPC 데이터가 올바르지 않다: {0}")]
    InvalidNpc(String),
    #[error("던전·숨은 장소가 올바르지 않다: {0}")]
    InvalidDungeon(String),
    #[error("흔적 체인이 올바르지 않다: {0}")]
    InvalidTrail(String),
    #[error("외교 데이터가 올바르지 않다: {0}")]
    InvalidDiplomacy(String),
}
