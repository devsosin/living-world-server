//! 정적 월드 검증: 배회 개체의 앵커·종·소속 참조.

use super::errors::WorldError;
use super::types::StaticWorld;
use super::validate::{ensure_unique, unknown};
use crate::roamer::{Roamer, RoamerAnchor};

/// 장소 앵커 배회 반경의 허용 범위 (km).
const RADIUS_RANGE_KM: (f64, f64) = (0.5, 10.0);

impl StaticWorld {
    /// 배회 개체: ID 중복, 앵커 장소·노선 존재, 노선형은 노선 종류, 종·세력 참조.
    pub(super) fn validate_roamers(&self) -> Result<(), WorldError> {
        let ids: Vec<String> = self.roamers.iter().map(|r| r.id.0.to_string()).collect();
        ensure_unique("배회 개체", ids.iter())?;
        for roamer in &self.roamers {
            self.validate_roamer(roamer)?;
        }
        Ok(())
    }

    fn validate_roamer(&self, roamer: &Roamer) -> Result<(), WorldError> {
        match &roamer.anchor {
            RoamerAnchor::Location {
                location,
                radius_km,
            } => {
                if roamer.kind.is_route_bound() {
                    return Err(WorldError::InvalidRoamer("여행자·상단은 노선에 묶는다"));
                }
                if self.map.location(location).is_none() {
                    return Err(unknown("장소", &location.0));
                }
                if !(RADIUS_RANGE_KM.0..=RADIUS_RANGE_KM.1).contains(radius_km) {
                    return Err(WorldError::InvalidRoamer("배회 반경이 범위를 벗어났다"));
                }
            }
            RoamerAnchor::Route { route } => {
                if !roamer.kind.is_route_bound() {
                    return Err(WorldError::InvalidRoamer(
                        "몬스터 무리·순찰은 장소에 묶는다",
                    ));
                }
                if self.map.route(route).is_none() {
                    return Err(unknown("경로", &route.0));
                }
            }
        }
        if let Some(species) = &roamer.species {
            self.require_species(species)?;
        }
        if let Some(faction) = &roamer.faction
            && self.factions.iter().all(|f| &f.id != faction)
        {
            return Err(unknown("세력", &faction.0));
        }
        Ok(())
    }
}
