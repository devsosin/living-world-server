//! 캐릭터별 자동 발견 탐색 게이지 (design/29 6.6, D-073 C·D-098): 체인별 게이지와 노출 여부.
//! 플레이어에게는 숫자가 아니라 결과(힌트·흔적)만 보인다 — 이 값은 서버 내부다.

use serde::{Deserialize, Serialize};

use crate::ids::TrailId;
use crate::time::GameTime;

/// 체인 하나의 탐색 상태.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainGauge {
    pub trail: TrailId,
    /// 0~6. 체인 첫 지점의 흔적 지각 반경 안에서 보낸 시간만 쌓인다.
    pub gauge: u32,
    /// 게이지 6 에 닿아 첫 지점이 `nearby` 에 드러났다 (한 번만, 게이지는 0 으로 돌아간다).
    #[serde(default, skip_serializing_if = "is_false")]
    pub exposed: bool,
}

/// 캐릭터의 탐색 상태. 건드린 체인만 든다 (캐릭터당 체인 수가 상한이라 틱은 상수 시간이다).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exploration {
    pub chains: Vec<ChainGauge>,
}

impl Exploration {
    /// 이 체인의 게이지 (없으면 0).
    pub fn gauge(&self, trail: &TrailId) -> u32 {
        self.entry(trail).map_or(0, |chain| chain.gauge)
    }

    /// 게이지 6 으로 첫 지점이 드러났는가.
    pub fn is_exposed(&self, trail: &TrailId) -> bool {
        self.entry(trail).is_some_and(|chain| chain.exposed)
    }

    /// 체인 항목 (없으면 새로 만든다).
    pub fn entry_mut(&mut self, trail: &TrailId) -> &mut ChainGauge {
        let index = match self.chains.iter().position(|chain| &chain.trail == trail) {
            Some(index) => index,
            None => {
                self.chains.push(ChainGauge {
                    trail: trail.clone(),
                    gauge: 0,
                    exposed: false,
                });
                self.chains.len() - 1
            }
        };
        &mut self.chains[index]
    }

    pub fn is_empty(&self) -> bool {
        self.chains.is_empty()
    }

    fn entry(&self, trail: &TrailId) -> Option<&ChainGauge> {
        self.chains.iter().find(|chain| &chain.trail == trail)
    }
}

/// 이미 알린 특수 행동 기록 (D-099): 같은 항목을 다시 알리지 않고, 만료 시각을 기억한다.
/// 후보가 사라지면(장소를 떠남) 기록도 지워 다시 생기면 새로 알린다. 서버 내부 상태다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecialOffer {
    pub id: String,
    pub expires_at: GameTime,
}

fn is_false(value: &bool) -> bool {
    !value
}
