//! 정적 월드 검증: 세력·영토·외교.

use std::collections::HashSet;

use super::errors::WorldError;
use super::types::StaticWorld;
use super::validate::{ensure_unique, unknown};

impl StaticWorld {
    /// 세력·영토 일관성: ID 중복, 자원 불변 조건, 지역마다 영토 하나, 대칭 외교.
    pub(super) fn validate_politics(&self) -> Result<(), WorldError> {
        ensure_unique("세력", self.factions.iter().map(|f| &f.id.0))?;
        ensure_unique("영토", self.territories.iter().map(|t| &t.region.0))?;
        for faction in &self.factions {
            faction.check().map_err(|source| WorldError::Faction {
                faction: faction.id.0.clone(),
                source,
            })?;
        }
        self.validate_diplomacy()?;
        for territory in &self.territories {
            territory.check().map_err(|source| WorldError::Territory {
                region: territory.region.0.clone(),
                source,
            })?;
            if self.map.regions.iter().all(|r| r.id != territory.region) {
                return Err(unknown("지역", &territory.region.0));
            }
            if self.factions.iter().all(|f| f.id != territory.controller) {
                return Err(unknown("세력", &territory.controller.0));
            }
        }
        let covered: HashSet<_> = self.territories.iter().map(|t| &t.region).collect();
        match self.map.regions.iter().find(|r| !covered.contains(&r.id)) {
            Some(region) => Err(WorldError::MissingTerritory(region.id.0.clone())),
            None => Ok(()),
        }
    }

    fn validate_diplomacy(&self) -> Result<(), WorldError> {
        for faction in &self.factions {
            for entry in &faction.diplomacy {
                let Some(other) = self.factions.iter().find(|f| f.id == entry.with) else {
                    return Err(unknown("세력", &entry.with.0));
                };
                if other.id == faction.id {
                    return Err(WorldError::InvalidDiplomacy(format!(
                        "{} 가 자기 자신과 외교한다",
                        faction.id.0
                    )));
                }
                if other.diplomacy_with(&faction.id) != Some(entry.state) {
                    return Err(WorldError::InvalidDiplomacy(format!(
                        "{} 와 {} 의 외교 상태가 서로 다르다",
                        faction.id.0, other.id.0
                    )));
                }
            }
        }
        Ok(())
    }
}
