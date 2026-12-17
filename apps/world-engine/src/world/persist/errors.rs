//! 영속 계층 오류.

use living_world_storage::StorageError;
use thiserror::Error;

/// 저장본의 스탯 체계 버전 (design/33, D-140). 스탯 체계(RULE_VERSION 17)에서 1 이다.
/// 옛 저장본에는 없어 0 으로 읽고, 이 값보다 낮은 저장본은 불러오지 않는다 (이행 경로 없음).
pub const STATS_SCHEMA: u32 = 1;

/// 저장·복원 오류.
#[derive(Debug, Error)]
pub enum PersistError {
    #[error("저장소 오류: {0}")]
    Storage(#[from] StorageError),
    #[error("저장된 월드를 복원할 수 없다: {0}")]
    Corrupt(String),
    /// 옛 스탯 체계로 저장된 캐릭터. 이 빌드는 저장된 캐릭터를 초기화한다 (D-140): 자동으로 지우지 않고
    /// 시작을 멈춘다. 테스트 서버는 `play-test/reset.sh`, 실서버는 소유자가 직접 초기화한 뒤 다시 띄운다.
    #[error(
        "저장된 캐릭터가 옛 스탯 체계(저장본 {found}, 필요 {required})라 불러오지 않는다. \
         이 빌드는 저장된 캐릭터를 초기화한다: 월드 저장소를 비우고 새로 시작해야 한다 (테스트 서버: play-test/reset.sh)"
    )]
    LegacyCharacter { found: u32, required: u32 },
}
