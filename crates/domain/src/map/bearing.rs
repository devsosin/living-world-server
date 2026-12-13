//! 8방위: 지도는 화면 좌표라 y 가 작은 쪽이 북쪽이다.

use serde::{Deserialize, Serialize};

use super::types::MapPoint;

/// 8방위.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bearing {
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
    Nw,
}

impl Bearing {
    /// 북부터 시계 방향 순서.
    const CLOCKWISE: [Bearing; 8] = [
        Bearing::N,
        Bearing::Ne,
        Bearing::E,
        Bearing::Se,
        Bearing::S,
        Bearing::Sw,
        Bearing::W,
        Bearing::Nw,
    ];

    /// `from` 에서 본 `to` 의 방위 (같은 지점이면 북).
    pub fn between(from: MapPoint, to: MapPoint) -> Bearing {
        let degrees = (to.x - from.x).atan2(from.y - to.y).to_degrees();
        let sector = (degrees / 45.0).round().rem_euclid(8.0) as usize;
        Bearing::CLOCKWISE[sector % Bearing::CLOCKWISE.len()]
    }

    /// 두 방위 사이의 45° 단위 차이 (0 같은 방향 ~ 4 정반대).
    pub fn turns_between(self, other: Bearing) -> u8 {
        let index = |b: Bearing| Bearing::CLOCKWISE.iter().position(|c| *c == b).unwrap_or(0) as i8;
        let diff = (index(self) - index(other)).rem_euclid(8);
        diff.min(8 - diff) as u8
    }

    /// 서술에 쓰는 한글 이름 ("북동").
    pub fn korean(self) -> &'static str {
        match self {
            Bearing::N => "북",
            Bearing::Ne => "북동",
            Bearing::E => "동",
            Bearing::Se => "남동",
            Bearing::S => "남",
            Bearing::Sw => "남서",
            Bearing::W => "서",
            Bearing::Nw => "북서",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn north_is_toward_smaller_y() {
        let origin = MapPoint { x: 30.0, y: 30.0 };
        let at = |x: f64, y: f64| Bearing::between(origin, MapPoint { x, y });
        assert_eq!(at(30.0, 20.0), Bearing::N);
        assert_eq!(at(40.0, 20.0), Bearing::Ne);
        assert_eq!(at(40.0, 30.0), Bearing::E);
        assert_eq!(at(40.0, 40.0), Bearing::Se);
        assert_eq!(at(30.0, 40.0), Bearing::S);
        assert_eq!(at(20.0, 40.0), Bearing::Sw);
        assert_eq!(at(20.0, 30.0), Bearing::W);
        assert_eq!(at(20.0, 20.0), Bearing::Nw);
        assert_eq!(Bearing::Ne.korean(), "북동");
        assert_eq!(Bearing::N.turns_between(Bearing::Nw), 1);
        assert_eq!(Bearing::N.turns_between(Bearing::S), 4);
        assert_eq!(Bearing::E.turns_between(Bearing::E), 0);
    }
}
