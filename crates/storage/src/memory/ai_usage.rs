//! 메모리 AI 사용량 저장소 (시험·개발용).

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use async_trait::async_trait;
use living_world_protocol::{AiLayer, AiUsageRow, UsageTotals};

use crate::error::StorageError;
use crate::port::AiUsageStore;

type Key = (String, String, String, String, String, String);

/// `(월드, 날짜, 계층, 공급자, 모델, 모드)` 로 쌓는 합계 표.
#[derive(Debug, Default)]
pub struct MemoryAiUsage {
    rows: Mutex<BTreeMap<Key, UsageTotals>>,
}

impl MemoryAiUsage {
    pub fn new() -> MemoryAiUsage {
        MemoryAiUsage::default()
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<Key, UsageTotals>> {
        self.rows
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[async_trait]
impl AiUsageStore for MemoryAiUsage {
    async fn add_ai_usage(&self, world_id: &str, rows: &[AiUsageRow]) -> Result<(), StorageError> {
        let mut table = self.lock();
        for row in rows {
            let layer = row.layer.as_str().to_owned();
            let key = (
                world_id.to_owned(),
                row.day.clone(),
                layer,
                row.provider.clone(),
                row.model.clone(),
                row.mode.clone(),
            );
            table.entry(key).or_default().add(&row.totals);
        }
        Ok(())
    }

    async fn ai_usage(
        &self,
        world_id: &str,
        from_day: &str,
        to_day: &str,
    ) -> Result<Vec<AiUsageRow>, StorageError> {
        let table = self.lock();
        let mut out = Vec::new();
        for ((world, day, layer, provider, model, mode), totals) in table.iter() {
            if world != world_id || day.as_str() < from_day || day.as_str() > to_day {
                continue;
            }
            let layer = AiLayer::parse(layer)
                .ok_or_else(|| StorageError::Corrupt(format!("모르는 AI 계층 {layer}")))?;
            out.push(AiUsageRow {
                day: day.clone(),
                layer,
                provider: provider.clone(),
                model: model.clone(),
                mode: mode.clone(),
                totals: *totals,
            });
        }
        Ok(out)
    }
}
