//! 꺾은선 경로 위 진행: 진행 시각 → 좌표, 판정 주기 지점.

use living_world_domain::map::MapPoint;

use super::path::TravelPath;

/// 경로 위 한 지점.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathSample {
    /// 출발 후 흐른 게임 초 (도착 시각으로 클램프).
    pub elapsed_seconds: u64,
    pub point: MapPoint,
    /// 속한 구간 번호 (`TravelPath::segments` 인덱스, 구간이 없으면 0).
    pub segment: usize,
    /// 목적지에 닿았는가.
    pub arrived: bool,
}

impl TravelPath {
    /// 출발 후 `elapsed_seconds` 에 있는 지점. 구간 안에서는 선형 보간, 도착 후엔 목적지.
    pub fn sample_at(&self, elapsed_seconds: u64) -> PathSample {
        self.sample_work(elapsed_seconds as f64)
    }

    /// 경로 시간(이 경로의 이동 수단 속도로 잰 게임 초) `work` 만큼 간 지점. 이동 수단이 바뀐 이동은
    /// 흐른 시간이 아니라 이 값으로 위치를 찾는다. `PathSample::elapsed_seconds` 는 `work` 를 반올림한 값이다.
    pub fn sample_work(&self, work: f64) -> PathSample {
        let total = self.total_seconds();
        let work = work.clamp(0.0, total as f64);
        let elapsed = work.round() as u64;
        let mut start = 0.0;
        for (index, segment) in self.segments.iter().enumerate() {
            let end = start + segment.seconds as f64;
            if work < end {
                let fraction = (work - start) / segment.seconds as f64;
                return PathSample {
                    elapsed_seconds: elapsed,
                    point: self.points[index].lerp(self.points[index + 1], fraction),
                    segment: index,
                    arrived: false,
                };
            }
            start = end;
        }
        PathSample {
            elapsed_seconds: elapsed,
            point: self.points[self.points.len() - 1],
            segment: self.segments.len().saturating_sub(1),
            arrived: true,
        }
    }

    /// 출발 후 `interval_seconds` 마다의 판정 지점. 마지막 조각(도착 시각)도 한 번 포함한다.
    /// 도착 시각이 주기의 배수면 중복 없이 한 번만 나온다. 총 시간 0 이면 비어 있다.
    pub fn samples_every(&self, interval_seconds: u64) -> Vec<PathSample> {
        let total = self.total_seconds();
        if total == 0 || interval_seconds == 0 {
            return vec![];
        }
        let mut samples: Vec<PathSample> = (1..=total / interval_seconds)
            .map(|n| self.sample_at(n * interval_seconds))
            .collect();
        if !total.is_multiple_of(interval_seconds) {
            samples.push(self.sample_at(total));
        }
        samples
    }
}
