//! 지도 데이터 검증: ID 중복, 존재하지 않는 참조, 도달 가능성.

use std::collections::HashSet;

use super::errors::MapError;
use super::graph::GameMap;
use super::terrain::Terrain;
use crate::ids::LocationId;

impl GameMap {
    /// 데이터 일관성을 검사한다: ID 중복, 존재하지 않는 참조, 시작 위치에서의 도달 가능성.
    /// 도달 가능성은 `blocked` 를 무시한다 (차단은 일시적인 런타임 상태).
    ///
    /// # Errors
    /// 처음 발견한 문제를 `MapError` 로 돌려준다.
    pub fn validate(&self, start: &LocationId) -> Result<(), MapError> {
        self.validate_unique_ids()?;
        self.validate_references()?;
        if self.location(start).is_none() {
            return Err(MapError::UnknownStart(start.clone()));
        }
        self.validate_reachable(start)
    }

    fn validate_unique_ids(&self) -> Result<(), MapError> {
        let mut regions = HashSet::new();
        for region in &self.regions {
            if !regions.insert(&region.id) {
                return Err(MapError::DuplicateRegion(region.id.clone()));
            }
        }
        let mut locations = HashSet::new();
        for location in &self.locations {
            if !locations.insert(&location.id) {
                return Err(MapError::DuplicateLocation(location.id.clone()));
            }
        }
        let mut routes = HashSet::new();
        for route in &self.routes {
            if !routes.insert(&route.id) {
                return Err(MapError::DuplicateRoute(route.id.clone()));
            }
        }
        Ok(())
    }

    fn validate_references(&self) -> Result<(), MapError> {
        for location in &self.locations {
            match self.terrain.terrain_at(location.point) {
                None => return Err(MapError::LocationOutOfBounds(location.id.clone())),
                Some(Terrain::Water) => {
                    return Err(MapError::LocationOnWater(location.id.clone()));
                }
                Some(_) => {}
            }
            if !self
                .regions
                .iter()
                .any(|region| region.id == location.region)
            {
                return Err(MapError::UnknownRegion {
                    location: location.id.clone(),
                    region: location.region.clone(),
                });
            }
        }
        for route in &self.routes {
            if route.a == route.b {
                return Err(MapError::RouteLoop(route.id.clone()));
            }
            for end in [&route.a, &route.b] {
                if self.location(end).is_none() {
                    return Err(MapError::UnknownRouteEnd {
                        route: route.id.clone(),
                        location: end.clone(),
                    });
                }
            }
            if self
                .route_length_km(route)
                .is_none_or(|length| length <= 0.0)
            {
                return Err(MapError::ZeroLength(route.id.clone()));
            }
        }
        Ok(())
    }

    fn validate_reachable(&self, start: &LocationId) -> Result<(), MapError> {
        let mut seen = HashSet::from([start]);
        let mut pending = vec![start];
        while let Some(current) = pending.pop() {
            for (_, next) in self.neighbors(current) {
                if seen.insert(next) {
                    pending.push(next);
                }
            }
        }
        match self
            .locations
            .iter()
            .find(|location| !seen.contains(&location.id))
        {
            Some(location) => Err(MapError::Unreachable(location.id.clone())),
            None => Ok(()),
        }
    }
}
