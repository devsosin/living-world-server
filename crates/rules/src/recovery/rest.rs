//! 휴식: 어디서 쉬는지, 쉴 수 있는지, 진행 중인 휴식.

use std::fmt::{self, Display, Formatter};
use std::iter::once;

use living_world_domain::ids::LocationId;
use living_world_domain::map::{GameMap, LocationKind};
use living_world_domain::time::{GameTime, Position};
use serde::{Deserialize, Serialize};

use super::calc::{Vitals, slowest_full_seconds};
use super::constants::{FIELD_REST_PERMILLE, SETTLEMENT_REST_PERMILLE};

/// 쉬는 곳: 거점이면 빠르고 야외면 느리다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestPlace {
    Settlement,
    Field,
}

impl RestPlace {
    /// 이 장소의 휴식 회복 비율 (분당 ‰).
    pub fn permille(self) -> u32 {
        match self {
            RestPlace::Settlement => SETTLEMENT_REST_PERMILLE,
            RestPlace::Field => FIELD_REST_PERMILLE,
        }
    }
}

/// 진행 중인 휴식: 시작 시각과 둘 다 가득 차는 시각 (시작 때 정해 저장한다).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestState {
    pub place: RestPlace,
    pub started_at: GameTime,
    pub full_at: GameTime,
    /// 휴식을 시작할 때의 HP 비율(퍼센트, 스킬 발견 조건이 읽는다). 옛 저장본은 100.
    #[serde(default = "full_percent")]
    pub start_hp_percent: u32,
}

/// 지금 하는 일.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Still,
    Moving,
    Resting,
}

/// 휴식을 시작할 수 없는 사유.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestError {
    AlreadyResting,
    Moving,
    AlreadyFull,
}

impl Display for RestError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            RestError::AlreadyResting => "이미 쉬고 있다",
            RestError::Moving => "이동 중에는 쉴 수 없다",
            RestError::AlreadyFull => "HP·MP 와 부대 유닛 HP 가 이미 가득하다",
        })
    }
}

/// 지금 위치에서 쉬는 곳: 거점 장소에 서 있으면 거점, 그 밖(경로 위·지도 위 지점·야외 장소)은 야외.
pub fn rest_place(map: &GameMap, position: &Position) -> RestPlace {
    match position {
        Position::AtNode { location } if is_settlement(map, location) => RestPlace::Settlement,
        _ => RestPlace::Field,
    }
}

fn is_settlement(map: &GameMap, location: &LocationId) -> bool {
    map.location(location)
        .is_some_and(|place| place.kind == LocationKind::Settlement)
}

/// 휴식을 시작할 수 있는가 (이동·전투 중이 아니고, 쉬는 중이 아니고, 캐릭터나 부대 유닛 중 회복할 것이 있어야 한다)
/// 가능하면 휴식 상태를 만든다. `full_at` 은 캐릭터와 유닛 중 가장 늦게 차는 시각이다.
///
/// # Errors
/// 이미 쉬는 중이거나, 이동 중이거나, 캐릭터 HP·MP 와 모든 유닛 HP 가 가득일 때.
pub fn can_rest(
    map: &GameMap,
    position: &Position,
    activity: Activity,
    vitals: Vitals,
    units: &[Vitals],
    now: GameTime,
) -> Result<RestState, RestError> {
    match activity {
        Activity::Resting => return Err(RestError::AlreadyResting),
        Activity::Moving => return Err(RestError::Moving),
        Activity::Still => {}
    }
    let place = rest_place(map, position);
    let everyone: Vec<Vitals> = once(vitals).chain(units.iter().copied()).collect();
    match slowest_full_seconds(&everyone, place.permille()) {
        Some(seconds) if seconds > 0 => Ok(RestState {
            place,
            started_at: now,
            full_at: GameTime(now.0 + seconds),
            start_hp_percent: hp_percent(vitals),
        }),
        _ => Err(RestError::AlreadyFull),
    }
}

fn full_percent() -> u32 {
    100
}

/// HP 비율(퍼센트, 버림).
fn hp_percent(vitals: Vitals) -> u32 {
    if vitals.max_hp == 0 {
        return 100;
    }
    u32::try_from(u64::from(vitals.hp) * 100 / u64::from(vitals.max_hp)).unwrap_or(100)
}
