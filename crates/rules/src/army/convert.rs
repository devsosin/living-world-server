//! 포획 결과 → 부대 유닛.

use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::monster::{MonsterSpecies, VariantTraitDef};
use living_world_domain::unit::{Unit, UnitGrowth, UnitKind, UnitStatus};

use crate::capture::TamedMonster;
use crate::variant::variant_stats;

/// 종 정의를 찾지 못했을 때 쓰는 이름.
const UNKNOWN_NAME: &str = "포획 몬스터";

/// 포획 개체를 유닛으로 바꾼다. 고유 ID 는 그대로다. 레벨 1·경험치 0·유대감 20 으로 시작한다.
/// 능력치는 종 정의의 `stats`(야생과 같은 1레벨 값)에 개체 변이(편차·능력치 특성)를 더한 값, 이름은 종 정의(`species`)에서 오고, 없으면 포획 때 값을 쓴다. HP 는 포획 시점 값이며
/// 최대 HP 를 넘지 않는다. HP 가 0 이면 부상 상태다. 종을 모르는 개체는 종 ID 를 `unknown` 으로 둔다.
pub fn unit_from_tamed(
    tamed: &TamedMonster,
    species: Option<&MonsterSpecies>,
    traits: &[VariantTraitDef],
) -> Unit {
    let stats = species.map_or(tamed.stats, |s| {
        variant_stats(s, 1, tamed.variant.as_ref(), traits)
    });
    let hp = tamed.hp.min(stats.max_hp);
    let species_id = tamed
        .species
        .clone()
        .or_else(|| species.map(|s| s.id.clone()))
        .unwrap_or_else(|| MonsterSpeciesId::new("unknown"));
    Unit {
        id: tamed.id,
        name: species.map_or_else(|| UNKNOWN_NAME.to_owned(), |s| s.name.clone()),
        kind: UnitKind::CapturedMonster {
            species: species_id,
        },
        stats,
        hp,
        status: if hp == 0 {
            UnitStatus::Injured
        } else {
            UnitStatus::Ready
        },
        growth: UnitGrowth {
            variant: tamed.variant.clone(),
            ..UnitGrowth::fresh()
        },
        upkeep: Default::default(),
        sheet: Default::default(),
    }
}
