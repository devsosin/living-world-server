//! 시드를 `DATABASE_URL` 의 DB 에 적용한다 (마이그레이션은 하지 않는다: `catalog` 스키마가 이미 있어야 한다).
//! `scripts/verify.sh` 가 덤프 일치를 확인하려고 일회용 DB 에 쓴다. 소스 커밋은 `WORLD_ENGINE_SOURCE_COMMIT`.

use std::env;
use std::error::Error;

use living_world_domain::world::seed_rows;
use living_world_storage::{CatalogStore, PgStorage};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let url = env::var("DATABASE_URL").map_err(|_| "DATABASE_URL 이 없다")?;
    let commit = env::var("WORLD_ENGINE_SOURCE_COMMIT")
        .ok()
        .filter(|commit| !commit.trim().is_empty());
    let storage = PgStorage::connect(&url).await?;
    let report = storage
        .apply_catalog(&seed_rows()?, commit.as_deref())
        .await?;
    println!(
        "catalog_version={} changed_rows={} content_hash={}",
        report.catalog_version,
        report.changes.len(),
        report.content_hash
    );
    Ok(())
}
