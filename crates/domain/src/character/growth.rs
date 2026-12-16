//! 직업 성장 표 (design/33 "직업 성장"): 1레벨 기본 스탯과 레벨당 자동 성장.
//!
//! 표의 원본은 카탈로그 시드 `catalog/seed/classes.json` 하나다. 캐릭터가 레벨업·직업 변경 때 카탈로그 없이도
//! 능력치를 다시 계산해야 하므로, 같은 시드를 빌드에 포함해 한 번 읽는다 (DB 카탈로그 행도 같은 시드에서 나온다).

use std::sync::OnceLock;

use super::classes::ClassDef;
use super::job::Job;
use crate::stats::{BaseStats, StatId};

/// 시드 원문 (빌드에 포함).
const CLASS_SEED: &str = include_str!("../../../../catalog/seed/classes.json");

/// 직업 하나의 성장 표.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobGrowth {
    /// 1레벨 기본 스탯.
    pub base: BaseStats,
    /// 레벨당 자동 성장 (1/1000 단위).
    pub growth_milli: BaseStats,
    /// 권장 배분 스탯.
    pub recommended: StatId,
}

impl JobGrowth {
    /// 그 레벨의 직업 스탯 (배분·수련 전): `기본 + floor(성장 × (레벨 − 1))`.
    pub fn at_level(&self, level: u32) -> BaseStats {
        self.base
            .grown_milli(self.growth_milli, level.saturating_sub(1))
    }
}

impl Job {
    /// 직업의 성장 표. 전직 직업(상인·파수꾼)은 표가 없어 모험가 표다: 실제 표는
    /// `Character::stat_totals` 가 고른 기본 직업으로 정한다.
    pub fn growth(self) -> JobGrowth {
        let id = if self.is_advanced() {
            Job::Adventurer
        } else {
            self
        };
        let table = table();
        table
            .iter()
            .find(|def| def.id == id)
            .and_then(|def| {
                Some(JobGrowth {
                    base: def.base?,
                    growth_milli: def.growth?,
                    recommended: def.recommended_stat?,
                })
            })
            .expect(
                "시드 classes.json 에 모든 기본 직업·모험가의 성장 표가 있다 (테스트가 확인한다)",
            )
    }
}

fn table() -> &'static [ClassDef] {
    static TABLE: OnceLock<Vec<ClassDef>> = OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str(CLASS_SEED).expect("시드 classes.json 은 ClassDef 목록이다")
    })
}
