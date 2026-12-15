//! 조우 무리 고정 값 (밸런스 가설, D-053·D-054).

/// 한 조우의 마릿수 절대 상한. 아군 최대 12명(D-034)과 맞서도 한 전투가 24명 안이다.
pub const ABSOLUTE_GROUP_CAP: u32 = 12;
/// 위험도 1 에서 적 전력이 플레이어 쪽 전력의 몇 %가 되도록 마릿수를 늘리는가.
pub const BASE_RATIO_PERCENT: u64 = 40;
/// 위험도가 1 오를 때마다 더해지는 비율 (%p). 위험도 5 에서 80% (합산 상한은 `MAX_RATIO_PERCENT`).
pub const DANGER_RATIO_PERCENT: u64 = 10;
/// 위험도·깊이를 합친 비율의 상한 (%). 우두머리·고레벨 개체가 끼는 깊은 곳도 대등한 싸움(100%) 아래로 둔다.
pub const MAX_RATIO_PERCENT: u64 = 70;
/// 플레이어 쪽 출전자가 한 명일 때 비율 상한 (%). 출전자가 한 명 늘 때마다 `SIDE_RATIO_STEP` 씩 오른다.
/// 혼자인 플레이어는 깊이가 아무리 깊어도 전력의 이 비율을 넘는 무리를 만나지 않는다 (바닥은 늘 1마리).
pub const SOLO_RATIO_PERCENT: u64 = 40;
pub const SIDE_RATIO_STEP: u64 = 10;
/// 종 기본 무리 크기를 지킬 수 있는 한도: 플레이어 쪽 전력이 그 무리 전력의 이 %를 넘을 때만 최소 마릿수가 늘어난다.
/// 혼자인 저레벨 플레이어가 무리에 압도되지 않게 하는 바닥이다.
pub const AFFORD_PERCENT: u64 = 200;

/// 깊이: 가장 가까운 정착지까지 거리(km) 가 `EDGE_KM` 이하면 가장자리, `DEEP_KM` 이상이면 깊음, 사이는 중간.
pub const EDGE_KM: f64 = 12.0;
pub const DEEP_KM: f64 = 24.0;
/// 세력 거점에서 이 거리(km) 안이면 중심.
pub const CORE_KM: f64 = 6.0;
/// 단계별(가장자리·중간·깊음·중심) 전력 비례 비율 가산(%p), 레벨 가산, 경험치·골드 배수(%).
pub const TIER_RATIO_BONUS: [u64; 4] = [0, 10, 20, 30];
pub const TIER_LEVEL_BONUS: [u32; 4] = [0, 0, 2, 4];
pub const TIER_REWARD_PERCENT: [u64; 4] = [100, 125, 150, 200];
/// 우두머리: 최대 HP·공격력 배수(%)와 경험치·골드 추가 배수(%).
pub const LEADER_HP_PERCENT: u32 = 150;
pub const LEADER_ATTACK_PERCENT: u32 = 130;
pub const LEADER_REWARD_PERCENT: u64 = 200;

/// 교역로 장소에서 이 거리(km) 안의 전투는 교역로 배경이다.
pub const TRADE_ROAD_KM: f64 = 2.0;
