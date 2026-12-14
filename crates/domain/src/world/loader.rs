//! 정적 월드 JSON 로딩(어댑터): 읽기·쓰기와 내장 데이터 진입점.

use super::constants::STATIC_WORLD_JSON;
use super::errors::WorldError;
use super::types::StaticWorld;

impl StaticWorld {
    /// JSON 에서 읽고 전체를 검증한다.
    ///
    /// # Errors
    /// 파싱 실패나 데이터 불일치를 `WorldError` 로 돌려준다.
    pub fn from_json(json: &str) -> Result<StaticWorld, WorldError> {
        let mut world: StaticWorld = serde_json::from_str(json)?;
        world.character.migrate_skills();
        world.validate()?;
        Ok(world)
    }

    /// 직렬화한 JSON. `from_json` 으로 다시 읽을 수 있다.
    ///
    /// # Errors
    /// 직렬화에 실패하면 `WorldError::Parse`.
    pub fn to_json(&self) -> Result<String, WorldError> {
        Ok(serde_json::to_string_pretty(self)?)
    }
}

/// 내장 정적 MVP 월드를 읽어 검증해 돌려준다.
///
/// # Errors
/// 내장 데이터가 깨졌을 때 (테스트가 막는다) `WorldError`.
pub fn static_world() -> Result<StaticWorld, WorldError> {
    StaticWorld::from_json(STATIC_WORLD_JSON)
}
