//! 카탈로그 적용: 시드를 `catalog` 스키마에 한 트랜잭션으로 멱등 적용한다 (`public` 은 건드리지 않는다).

use std::collections::BTreeMap;

use living_world_domain::world::{CatalogRows, catalog_tables};
use sqlx::types::Json;
use sqlx::{AssertSqlSafe, PgPool, Row, query};

use crate::catalog::{ApplyReport, CatalogChange, ChangeOp, StoredRow, content_hash, plan};
use crate::error::StorageError;

/// 동시에 뜬 엔진 둘이 같은 적용을 겹쳐 하지 않게 하는 advisory lock 키 (`catalog` 의 ASCII).
const APPLY_LOCK_KEY: i64 = 0x0063_6174_616c_6f67;

pub(super) async fn apply(
    pool: &PgPool,
    seed: &CatalogRows,
    source_commit: Option<&str>,
) -> Result<ApplyReport, StorageError> {
    let tables = catalog_tables();
    let mut tx = pool.begin().await?;
    query("SELECT pg_advisory_xact_lock($1)")
        .bind(APPLY_LOCK_KEY)
        .execute(&mut *tx)
        .await?;
    let version: i32 = query("SELECT catalog_version FROM catalog.meta")
        .fetch_one(&mut *tx)
        .await?
        .try_get("catalog_version")?;

    let mut stored: BTreeMap<String, Vec<StoredRow>> = BTreeMap::new();
    for table in tables {
        // 표 이름은 domain 의 고정 상수 목록에서만 온다.
        let sql = format!(
            "SELECT id, data, version, retired_at IS NOT NULL AS retired FROM catalog.{} ORDER BY id",
            table.name
        );
        let rows = query(AssertSqlSafe(sql)).fetch_all(&mut *tx).await?;
        let mut list = Vec::with_capacity(rows.len());
        for row in rows {
            list.push(StoredRow {
                id: row.try_get("id")?,
                data: row.try_get::<Json<serde_json::Value>, _>("data")?.0,
                version: row.try_get("version")?,
                retired: row.try_get("retired")?,
            });
        }
        stored.insert(table.name.to_owned(), list);
    }

    let hash = content_hash(tables, seed);
    let changes = plan(tables, seed, &stored);
    if changes.is_empty() {
        tx.commit().await?;
        return Ok(ApplyReport {
            catalog_version: version,
            content_hash: hash,
            changes,
        });
    }

    let next = version + 1;
    for change in &changes {
        write_change(&mut tx, change, next, source_commit).await?;
    }
    query(
        "UPDATE catalog.meta SET catalog_version = $1, content_hash = $2, source_commit = $3, applied_at = now()",
    )
    .bind(next)
    .bind(&hash)
    .bind(source_commit)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(ApplyReport {
        catalog_version: next,
        content_hash: hash,
        changes,
    })
}

async fn write_change(
    tx: &mut sqlx::PgConnection,
    change: &CatalogChange,
    version: i32,
    source_commit: Option<&str>,
) -> Result<(), StorageError> {
    let table = &change.table;
    let sql = match change.op {
        ChangeOp::Insert => format!("INSERT INTO catalog.{table} (id, data) VALUES ($1, $2)"),
        ChangeOp::Update => format!(
            "UPDATE catalog.{table} SET data = $2, version = version + 1, updated_at = now(), retired_at = NULL WHERE id = $1"
        ),
        ChangeOp::Retire => format!(
            "UPDATE catalog.{table} SET version = version + 1, updated_at = now(), retired_at = now() WHERE id = $1"
        ),
    };
    let write = query(AssertSqlSafe(sql)).bind(&change.id);
    match change.op {
        ChangeOp::Retire => write.execute(&mut *tx).await?,
        ChangeOp::Insert | ChangeOp::Update => {
            write
                .bind(change.after.as_ref().map(Json))
                .execute(&mut *tx)
                .await?
        }
    };
    query(
        "INSERT INTO catalog.changes (version, table_name, id, op, before, after, source_commit) VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(version)
    .bind(table)
    .bind(&change.id)
    .bind(change.op.as_str())
    .bind(change.before.as_ref().map(Json))
    .bind(change.after.as_ref().map(Json))
    .bind(source_commit)
    .execute(&mut *tx)
    .await?;
    Ok(())
}
