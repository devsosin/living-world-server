//! 메모리 카탈로그 저장소: PostgreSQL 어댑터와 같은 적용 계획(`plan`)을 쓴다.

use std::collections::BTreeMap;

use async_trait::async_trait;
use living_world_domain::world::{CatalogRows, catalog_tables};

use super::MemoryStorage;
use crate::catalog::{ApplyReport, CatalogSnapshot, ChangeOp, StoredRow, content_hash, plan};
use crate::error::StorageError;
use crate::port::CatalogStore;

/// 표별 저장 행과 변경 번호.
#[derive(Debug, Default)]
pub(super) struct MemoryCatalog {
    tables: BTreeMap<String, Vec<StoredRow>>,
    version: i32,
    hash: String,
}

#[async_trait]
impl CatalogStore for MemoryStorage {
    async fn apply_catalog(
        &self,
        seed: &CatalogRows,
        _source_commit: Option<&str>,
    ) -> Result<ApplyReport, StorageError> {
        let tables = catalog_tables();
        let mut catalog = self
            .catalog
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let hash = content_hash(tables, seed);
        let changes = plan(tables, seed, &catalog.tables);
        if !changes.is_empty() {
            catalog.version += 1;
            catalog.hash.clone_from(&hash);
            for change in &changes {
                let rows = catalog.tables.entry(change.table.clone()).or_default();
                match (change.op, rows.iter_mut().find(|row| row.id == change.id)) {
                    (ChangeOp::Insert, _) => rows.push(StoredRow {
                        id: change.id.clone(),
                        data: change.after.clone().unwrap_or_default(),
                        version: 1,
                        retired: false,
                    }),
                    (ChangeOp::Update, Some(row)) => {
                        row.data = change.after.clone().unwrap_or_default();
                        row.version += 1;
                        row.retired = false;
                    }
                    (ChangeOp::Retire, Some(row)) => {
                        row.version += 1;
                        row.retired = true;
                    }
                    (_, None) => {}
                }
            }
        }
        Ok(ApplyReport {
            catalog_version: catalog.version,
            content_hash: hash,
            changes,
        })
    }

    async fn load_catalog(&self) -> Result<CatalogSnapshot, StorageError> {
        let catalog = self
            .catalog
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(CatalogSnapshot {
            catalog_version: catalog.version,
            content_hash: catalog.hash.clone(),
            tables: catalog.tables.clone(),
        })
    }
}
