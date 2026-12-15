//! 유효 지각 반경 `R = 5 km × 지형 배율 × 시간대 배율` (하한 0.8·상한 8 km).

use living_world_domain::map::Terrain;
use living_world_domain::time::GameTime;

use super::constants::{BASE_RADIUS_KM, MAX_RADIUS_KM, MIN_RADIUS_KM};

/// 게임 시각의 시간대.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DayPhase {
    /// 20~05시.
    Night,
    /// 05~06시.
    Dawn,
    /// 06~18시.
    Day,
    /// 18~20시.
    Dusk,
}

impl DayPhase {
    /// `time` 의 시간대.
    pub fn at(time: GameTime) -> DayPhase {
        match time.to_calendar().hour {
            6..=17 => DayPhase::Day,
            5 => DayPhase::Dawn,
            18 | 19 => DayPhase::Dusk,
            _ => DayPhase::Night,
        }
    }

    /// 시간대 배율: 낮 1.0, 새벽·황혼 0.7, 밤 0.4.
    pub fn multiplier(self) -> f64 {
        match self {
            DayPhase::Day => 1.0,
            DayPhase::Dawn | DayPhase::Dusk => 0.7,
            DayPhase::Night => 0.4,
        }
    }
}

/// 지형 배율: 평지·물 1.0, 구릉·산지 1.2, 늪 0.7, 숲 0.5.
pub fn terrain_multiplier(terrain: Terrain) -> f64 {
    match terrain {
        Terrain::Plain | Terrain::Water => 1.0,
        Terrain::Hills | Terrain::Mountains => 1.2,
        Terrain::Swamp => 0.7,
        Terrain::Forest => 0.5,
    }
}

/// 캐릭터가 선 칸의 지형과 게임 시각으로 정한 유효 반경 (km).
pub fn effective_radius_km(terrain: Terrain, time: GameTime) -> f64 {
    clamp_radius(BASE_RADIUS_KM * terrain_multiplier(terrain) * DayPhase::at(time).multiplier())
}

/// `effective_radius_km` 에 정찰 숙련 배율을 곱한 반경 (상한 안에서).
pub fn effective_radius_scaled(terrain: Terrain, time: GameTime, factor: f64) -> f64 {
    clamp_radius(
        BASE_RADIUS_KM * terrain_multiplier(terrain) * DayPhase::at(time).multiplier() * factor,
    )
}

fn clamp_radius(km: f64) -> f64 {
    km.clamp(MIN_RADIUS_KM, MAX_RADIUS_KM)
}

#[cfg(test)]
mod tests {
    use living_world_domain::time::CalendarTime;

    use super::*;

    fn at_hour(hour: u64) -> GameTime {
        GameTime::from_calendar(CalendarTime {
            year: 1,
            day: 10,
            hour,
            minute: 0,
            second: 0,
        })
        .unwrap()
    }

    #[test]
    fn day_phases_follow_the_clock() {
        let phases: Vec<DayPhase> = [4, 5, 6, 17, 18, 19, 20, 23, 0]
            .iter()
            .map(|h| DayPhase::at(at_hour(*h)))
            .collect();
        use DayPhase::{Dawn, Day, Dusk, Night};
        assert_eq!(
            phases,
            [Night, Dawn, Day, Day, Dusk, Dusk, Night, Night, Night]
        );
    }

    #[test]
    fn radius_shrinks_in_forests_and_at_night() {
        assert!((effective_radius_km(Terrain::Plain, at_hour(12)) - 5.0).abs() < 1e-9);
        assert!((effective_radius_km(Terrain::Forest, at_hour(12)) - 2.5).abs() < 1e-9);
        assert!((effective_radius_km(Terrain::Forest, at_hour(23)) - 1.0).abs() < 1e-9);
        assert!((effective_radius_km(Terrain::Swamp, at_hour(18)) - 2.45).abs() < 1e-9);
        assert!((effective_radius_km(Terrain::Hills, at_hour(12)) - 6.0).abs() < 1e-9);
    }

    #[test]
    fn radius_is_clamped_to_the_limits() {
        assert_eq!(clamp_radius(0.1), 0.8);
        assert_eq!(clamp_radius(30.0), 8.0);
        assert_eq!(clamp_radius(3.0), 3.0);
    }
}
