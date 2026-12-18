//! 요청자의 자리: 월드 액터 손잡이와 요청자·고른 캐릭터를 묶는다. 사용 사례는 `store.run` 대신 `seat.run` 만 부르면
//! 소유 검사와 활성 캐릭터 전환이 입구에서 한 번에 끝나, 다른 캐릭터의 상태에 닿을 길이 없다.

use super::Player;
use crate::world::errors::WorldError;
use crate::world::repository::WorldStore;
use crate::world::types::WorldState;

/// 월드 손잡이 + 요청자. 손잡이는 복제해도 같은 액터를 가리키고, 요청마다 하나 만든다.
#[derive(Debug, Clone)]
pub struct Seat {
    store: WorldStore,
    player: Player,
}

impl Seat {
    pub fn new(store: &WorldStore, player: &Player) -> Seat {
        Seat {
            store: store.clone(),
            player: player.clone(),
        }
    }

    /// 월드 손잡이 (캐릭터와 무관한 신호: `wake` 같은 것).
    pub fn store(&self) -> &WorldStore {
        &self.store
    }

    /// `WorldStore::run_for` 와 같다: 요청자의 캐릭터를 활성으로 올려 작업을 돌린다.
    ///
    /// # Errors
    /// `FORBIDDEN`(남의 캐릭터), `TARGET_NOT_FOUND`(캐릭터 없음), 액터가 멈췄으면 `Unavailable`.
    pub async fn run<R, F>(&self, work: F) -> Result<R, WorldError>
    where
        R: Send + 'static,
        F: FnOnce(&mut WorldState) -> R + Send + 'static,
    {
        self.store
            .run_for(self.player.caller.clone(), self.player.character, work)
            .await
    }
}

/// 요청자를 따로 정하지 않은 손잡이는 세션 없는 단일 플레이어 자리다 (시작 조립·시험·서버 안쪽 호출).
impl From<&WorldStore> for Seat {
    fn from(store: &WorldStore) -> Seat {
        Seat::new(store, &Player::legacy())
    }
}

/// 같은 자리를 여러 번 쓰는 호출(재접속 요약 → 구독)이 복제를 직접 하지 않게 한다.
impl From<&Seat> for Seat {
    fn from(seat: &Seat) -> Seat {
        seat.clone()
    }
}
