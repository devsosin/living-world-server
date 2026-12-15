//! 저장소: 포트(`WorldStorage`)와 구현 — PostgreSQL + SQLx 어댑터, 시험용 메모리 구현.
//! SQL 은 이 crate 안에만 있고 domain·rules 는 SQL 을 모른다.

mod catalog;
mod error;
mod memory;
mod model;
mod port;
mod postgres;

pub use catalog::{ApplyReport, CatalogChange, CatalogSnapshot, ChangeOp, StoredRow};
pub use error::StorageError;
pub use memory::MemoryStorage;
pub use model::{DocRecord, JobRecord, PersistedWorld, RoamerRecord};
pub use port::{CatalogStore, WorldStorage};
pub use postgres::PgStorage;
