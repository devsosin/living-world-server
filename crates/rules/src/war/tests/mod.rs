//! 분대 집계 국경전: 300 대 200 시나리오, 경계(사기 붕괴·후퇴·전멸), 결정론, 규모.

mod determinism;
mod scenario;
mod setup;

use living_world_domain::ids::FactionId;
use living_world_domain::map::Terrain;

use super::*;

pub(super) fn side(name: &str, squads: &[(UnitClass, u32)]) -> WarSide {
    WarSide::new(
        FactionId::new(name),
        squads
            .iter()
            .enumerate()
            .map(|(index, &(class, troops))| {
                Squad::new(u32::try_from(index).unwrap(), class, troops)
            })
            .collect(),
    )
}

/// 오크 300 (보병 150·기병 50·궁병 100) 대 왕국 200 (보병 120·궁병 80), 방어는 평지.
pub(super) fn border_war() -> WarState {
    WarState::new(
        side(
            "redfang_orcs",
            &[
                (UnitClass::Infantry, 150),
                (UnitClass::Cavalry, 50),
                (UnitClass::Archer, 100),
            ],
        ),
        side(
            "arden_kingdom",
            &[(UnitClass::Infantry, 120), (UnitClass::Archer, 80)],
        ),
        Terrain::Plain,
    )
}
