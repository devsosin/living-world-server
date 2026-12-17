//! 지역 깊이 (D-054): 가까운 정착지에서 멀수록, 세력 거점에 가까울수록 조우 무리가 크고 세다.
//! 지도 좌표에서 파생한다 — 데이터 변경이 없고 지점 이동으로 장소 밖에 서도 적용된다.

use living_world_domain::attributes::Attributes;
use living_world_domain::map::{GameMap, LocationKind, MapPoint};

use super::constants::{
    CORE_KM, DEEP_KM, EDGE_KM, LEADER_ATTACK_PERCENT, LEADER_HP_PERCENT, TIER_LEVEL_BONUS,
    TIER_RATIO_BONUS, TIER_REWARD_PERCENT,
};

/// 깊이 단계. 번호(0~3)가 저장·와이어 값이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DepthTier {
    /// 정착지 가장자리: 순하다.
    Edge,
    Mid,
    /// 정착지에서 멀다: 우두머리가 이끈다.
    Deep,
    /// 세력 거점의 중심.
    Core,
}

impl DepthTier {
    /// 저장·와이어 번호 (0~3).
    pub fn index(self) -> u8 {
        self as u8
    }

    /// 번호에서 단계 (범위 밖은 `Edge`: 옛 저장본은 0 이다).
    pub fn from_index(index: u8) -> DepthTier {
        match index {
            1 => DepthTier::Mid,
            2 => DepthTier::Deep,
            3 => DepthTier::Core,
            _ => DepthTier::Edge,
        }
    }

    /// 적 전력 비례 비율에 더하는 %p.
    pub fn ratio_bonus(self) -> u64 {
        TIER_RATIO_BONUS[self as usize]
    }

    /// 성장표가 있는 종의 레벨 가산 (플레이어 레벨이 상한은 호출자가 건다).
    pub fn level_bonus(self) -> u32 {
        TIER_LEVEL_BONUS[self as usize]
    }

    /// 경험치·골드 배수 (%).
    pub fn reward_percent(self) -> u64 {
        TIER_REWARD_PERCENT[self as usize]
    }

    /// 무리 첫 마리가 우두머리인가 (무리가 둘 이상일 때).
    pub fn has_leader(self) -> bool {
        self >= DepthTier::Deep
    }
}

/// 지점의 깊이: 세력 거점(`Stronghold`) `CORE_KM` 안이면 중심, 아니면 가장 가까운 정착지까지 거리로 정한다.
/// 정착지가 지도에 없으면 가장자리다.
pub fn depth_at(map: &GameMap, point: MapPoint) -> DepthTier {
    let near = |kind: LocationKind| {
        map.locations
            .iter()
            .filter(|location| location.kind == kind)
            .map(|location| point.distance(location.point))
            .min_by(f64::total_cmp)
    };
    if near(LocationKind::Stronghold).is_some_and(|km| km <= CORE_KM) {
        return DepthTier::Core;
    }
    match near(LocationKind::Settlement) {
        Some(km) if km >= DEEP_KM => DepthTier::Deep,
        Some(km) if km > EDGE_KM => DepthTier::Mid,
        _ => DepthTier::Edge,
    }
}

/// 우두머리 능력치: 최대 HP·공격력을 키운다 (나머지는 그대로).
pub fn leader_stats(stats: Attributes) -> Attributes {
    Attributes {
        max_hp: stats.max_hp * LEADER_HP_PERCENT / 100,
        attack: stats.attack * LEADER_ATTACK_PERCENT / 100,
        ..stats
    }
}

/// 적 한 마리의 경험치·골드 몫: 단계 배수에 우두머리면 `LEADER_REWARD_PERCENT` 를 곱한다 (내림).
pub fn scaled_reward(base: u32, tier: DepthTier, leader: bool) -> u32 {
    let mut value = u64::from(base) * tier.reward_percent() / 100;
    if leader {
        value = value * super::constants::LEADER_REWARD_PERCENT / 100;
    }
    u32::try_from(value).unwrap_or(u32::MAX)
}
