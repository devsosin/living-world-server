//! 단련: 활동 카운터로 5단계가 자라는 패시브 (design/33 "단련", D-125 A).
//!
//! 정의는 이 표 한 곳이다(무기 숙련 4계열은 단련의 한 종류). 카운터는 걷기·맷집만 `PassiveCounters` 에 두고,
//! 무기 숙련 카운터는 기존 `WeaponProficiency`(저장 형식 그대로)가 갖는다. 단계는 항상 카운터에서 파생한다.
//! 수련(스탯 +1, `training`)과는 분리된 값이고, 같은 활동 이벤트가 두 카운터를 각각 올린다.

use serde::{Deserialize, Serialize};

use super::mastery::MASTERY_THRESHOLDS;
use super::types::Character;
use crate::item::WeaponType;
use crate::time::{HOURS_PER_DAY, MINUTES_PER_HOUR, SECONDS_PER_MINUTE};

/// 걷기 카운터 하루 반영 상한 (게임 분, 12시간). 가설: 시뮬레이션 뒤 확정.
pub const WALKING_DAILY_CAP_MINUTES: u64 = 12 * MINUTES_PER_HOUR;

/// 맷집 카운터 전투당 반영 상한 (피격 횟수). 가설: 시뮬레이션 뒤 확정.
pub const TOUGHNESS_BATTLE_CAP: u32 = 30;

/// 달리기 시간이 걷기 카운터에 반영되는 배율 (%).
pub const RUN_WALKING_PERCENT: u64 = 150;

/// 게임 하루의 초.
pub const SECONDS_PER_DAY: u64 = HOURS_PER_DAY * MINUTES_PER_HOUR * SECONDS_PER_MINUTE;

/// 단련 정의표.
pub const PASSIVES: [PassiveDef; 8] = [
    PassiveDef {
        id: "walking",
        kind: PassiveKind::Walking,
        thresholds: [600, 1800, 4200, 9000],
        enabled: true,
    },
    PassiveDef {
        id: "toughness",
        kind: PassiveKind::Toughness,
        thresholds: [40, 120, 280, 600],
        enabled: true,
    },
    PassiveDef {
        id: "weapon_sword",
        kind: PassiveKind::Weapon(WeaponType::Sword),
        thresholds: MASTERY_THRESHOLDS,
        enabled: true,
    },
    PassiveDef {
        id: "weapon_staff",
        kind: PassiveKind::Weapon(WeaponType::Staff),
        thresholds: MASTERY_THRESHOLDS,
        enabled: true,
    },
    PassiveDef {
        id: "weapon_dagger",
        kind: PassiveKind::Weapon(WeaponType::Dagger),
        thresholds: MASTERY_THRESHOLDS,
        enabled: true,
    },
    PassiveDef {
        id: "weapon_bow",
        kind: PassiveKind::Weapon(WeaponType::Bow),
        thresholds: MASTERY_THRESHOLDS,
        enabled: true,
    },
    PassiveDef {
        id: "gathering",
        kind: PassiveKind::Gathering,
        thresholds: [10, 30, 70, 150],
        enabled: false,
    },
    PassiveDef {
        id: "crafting",
        kind: PassiveKind::Crafting,
        thresholds: [10, 30, 70, 150],
        enabled: false,
    },
];

/// 단련 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassiveKind {
    Walking,
    Toughness,
    Weapon(WeaponType),
    /// 행동이 생길 때 켠다 (PHASE 5).
    Gathering,
    /// 행동이 생길 때 켠다 (PHASE 5, SRV-82).
    Crafting,
}

/// 단련 정의 한 행.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassiveDef {
    pub id: &'static str,
    pub kind: PassiveKind,
    /// 2~5 단계가 되는 카운터 값 (걷기는 분, 맷집은 피격 횟수, 무기는 적중 횟수).
    pub thresholds: [u32; 4],
    /// 카운터를 올리는 행동이 있는가. 꺼진 행은 정의만 있다.
    pub enabled: bool,
}

impl PassiveDef {
    /// 종류의 정의 행.
    pub fn of(kind: PassiveKind) -> &'static PassiveDef {
        PASSIVES
            .iter()
            .find(|def| def.kind == kind)
            .unwrap_or(&PASSIVES[0])
    }

    /// 무기 계열의 정의 행.
    pub fn weapon(weapon: WeaponType) -> &'static PassiveDef {
        PassiveDef::of(PassiveKind::Weapon(weapon))
    }

    /// 카운터가 가리키는 단계 (1~5).
    pub fn level(&self, counter: u32) -> u32 {
        1 + self.thresholds.iter().filter(|&&t| counter >= t).count() as u32
    }

    /// 카운터에서 다음 단계가 되는 값 (최고 단계면 `None`).
    pub fn next_at(&self, counter: u32) -> Option<u32> {
        self.thresholds.iter().copied().find(|&t| counter < t)
    }
}

impl Character {
    /// 단련 ID(`PASSIVES`)의 지금 단계 (1~5). 정의표에 없는 ID 는 `None`.
    pub fn passive_level(&self, passive: &str) -> Option<u32> {
        let def = PASSIVES.iter().find(|def| def.id == passive)?;
        let counter = match def.kind {
            PassiveKind::Weapon(weapon) => self
                .weapon_proficiency
                .iter()
                .find(|p| p.weapon_type == weapon)
                .map_or(0, |p| p.counter),
            kind => self.passives.value(kind),
        };
        Some(def.level(counter))
    }
}

/// 걷기·맷집 카운터 (서버 내부 값, 단계는 파생). 옛 저장본에는 없고 0 에서 시작한다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassiveCounters {
    /// 걸은 시간(달리기는 ×1.5 로 센 가중 게임 초). 분 = 이 값 ÷ 60.
    pub walking_seconds: u64,
    /// 걷기 일 상한이 마지막으로 셈한 게임 날짜 (`게임 초 ÷ 86400`).
    pub walking_day: u64,
    /// `walking_day` 에 이미 반영한 가중 게임 초.
    pub walking_today: u64,
    /// 실제 피해를 입은 피격 횟수 (전투당 상한 적용 뒤).
    pub toughness_hits: u32,
}

impl PassiveCounters {
    /// 걷기 카운터 (게임 분).
    pub fn walking_minutes(&self) -> u32 {
        u32::try_from(self.walking_seconds / SECONDS_PER_MINUTE).unwrap_or(u32::MAX)
    }

    /// 종류별 카운터 값 (무기·꺼진 행은 이 구조가 갖지 않아 0).
    pub fn value(&self, kind: PassiveKind) -> u32 {
        match kind {
            PassiveKind::Walking => self.walking_minutes(),
            PassiveKind::Toughness => self.toughness_hits,
            _ => 0,
        }
    }

    /// 걷기·맷집 단계 (1~5).
    pub fn level(&self, kind: PassiveKind) -> u32 {
        PassiveDef::of(kind).level(self.value(kind))
    }

    /// 걷기를 올린다: `walk_seconds` 걷고 `run_seconds` 달린 시간을 `day`(게임 날짜) 의 일 상한 안에서 반영한다.
    /// 반영한 가중 게임 초를 돌려준다. 같은 날 상한을 넘는 몫은 버린다(이월하지 않는다).
    pub fn add_walking(&mut self, day: u64, walk_seconds: u64, run_seconds: u64) -> u64 {
        if self.walking_day != day {
            self.walking_day = day;
            self.walking_today = 0;
        }
        let weighted =
            walk_seconds.saturating_add(run_seconds.saturating_mul(RUN_WALKING_PERCENT) / 100);
        let room =
            (WALKING_DAILY_CAP_MINUTES * SECONDS_PER_MINUTE).saturating_sub(self.walking_today);
        let added = weighted.min(room);
        self.walking_today += added;
        self.walking_seconds = self.walking_seconds.saturating_add(added);
        added
    }

    /// 피격을 올린다: 전투 한 번에 `TOUGHNESS_BATTLE_CAP` 회까지. 반영한 횟수를 돌려준다.
    pub fn add_toughness(&mut self, hits_in_battle: u32) -> u32 {
        let added = hits_in_battle.min(TOUGHNESS_BATTLE_CAP);
        self.toughness_hits = self.toughness_hits.saturating_add(added);
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_follow_the_thresholds() {
        let walking = PassiveDef::of(PassiveKind::Walking);
        assert_eq!(walking.level(0), 1);
        assert_eq!(walking.level(599), 1);
        assert_eq!(walking.level(600), 2);
        assert_eq!(walking.level(9_000), 5);
        assert_eq!(walking.next_at(600), Some(1_800));
        assert_eq!(walking.next_at(9_000), None);
    }

    #[test]
    fn weapon_rows_keep_the_mastery_thresholds() {
        for weapon in [
            WeaponType::Sword,
            WeaponType::Staff,
            WeaponType::Dagger,
            WeaponType::Bow,
        ] {
            assert_eq!(PassiveDef::weapon(weapon).thresholds, MASTERY_THRESHOLDS);
        }
    }

    #[test]
    fn running_counts_one_and_a_half_times() {
        let mut counters = PassiveCounters::default();
        assert_eq!(counters.add_walking(0, 0, 600), 900);
        assert_eq!(counters.walking_minutes(), 15);
    }

    #[test]
    fn walking_stops_at_the_daily_cap_and_resets_the_next_day() {
        let mut counters = PassiveCounters::default();
        // 하루에 20시간을 걸어도 12시간만 센다 (왕복 반복 방지).
        counters.add_walking(3, 20 * 3_600, 0);
        counters.add_walking(3, 3_600, 0);
        assert_eq!(counters.walking_minutes(), 720);
        counters.add_walking(4, 3_600, 0);
        assert_eq!(counters.walking_minutes(), 780);
    }

    #[test]
    fn toughness_is_capped_per_battle() {
        let mut counters = PassiveCounters::default();
        assert_eq!(counters.add_toughness(500), 30);
        assert_eq!(counters.toughness_hits, 30);
        assert_eq!(counters.level(PassiveKind::Toughness), 1);
        counters.add_toughness(10);
        assert_eq!(counters.level(PassiveKind::Toughness), 2);
    }
}
