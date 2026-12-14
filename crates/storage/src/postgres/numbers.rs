//! `u64` ↔ PostgreSQL `bigint`(i64) 변환. 범위를 넘으면 깨진 데이터로 본다.

use crate::error::StorageError;

pub(super) fn to_db(value: u64) -> Result<i64, StorageError> {
    i64::try_from(value).map_err(|_| StorageError::Corrupt(format!("{value} 는 bigint 를 넘는다")))
}

pub(super) fn from_db(value: i64) -> Result<u64, StorageError> {
    u64::try_from(value).map_err(|_| StorageError::Corrupt(format!("음수 값 {value}")))
}
