//! 직업 제안 평가 (design/21 "직업 획득 경로"). 제안은 **시간으로 사라지지 않는다**: 지금 캐릭터가 고를 수 있는
//! 직업(요건 충족 후보)이 곧 제안이고, 다른 직업으로 바뀌어 요건을 더는 맞추지 못할 때만 목록에서 빠진다.
//! 순수 계산이다: 언제 다시 평가하고 어떤 알림을 보내는지는 엔진이 정한다.

use living_world_domain::character::{Character, ClassDef, ClassKind, Job, class_def};

use super::options::{advance_options, basic_options};

/// 지금 열려 있는 제안 하나: 직업과 그 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenOffer {
    pub job: Job,
    pub kind: ClassKind,
}

/// 지금 요건을 채운 제안 전부 (기본 직업 후보 → 전직 후보, 각각 정의 순서).
pub fn open_offers(classes: &[ClassDef], character: &Character) -> Vec<OpenOffer> {
    basic_options(classes, character)
        .into_iter()
        .chain(advance_options(classes, character))
        .filter_map(|job| {
            class_def(classes, job).map(|def| OpenOffer {
                job,
                kind: def.kind,
            })
        })
        .collect()
}
