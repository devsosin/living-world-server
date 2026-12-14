//! 월드별 접속자 수: 접속이 모두 끊긴 월드의 전투는 자동 조종으로 돈다 (D-017).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// 월드 ID → 열린 연결 수. 복제해도 같은 표를 가리킨다.
#[derive(Debug, Clone, Default)]
pub(in crate::battle) struct Presence {
    /// `None` 이면 접속을 추적하지 않는다 (직접 전투를 시작하는 시험·헤드리스 사용): 늘 있는 것으로 본다.
    counts: Option<Arc<Mutex<HashMap<String, usize>>>>,
}

impl Presence {
    pub fn tracked() -> Presence {
        Presence {
            counts: Some(Arc::default()),
        }
    }

    /// 연결이 열렸다. 이 월드의 첫 연결이면 `true`.
    pub fn join(&self, world_id: &str) -> bool {
        self.change(world_id, |count| {
            *count += 1;
            *count == 1
        })
    }

    /// 연결이 닫혔다. 이 월드의 마지막 연결이면 `true`.
    pub fn leave(&self, world_id: &str) -> bool {
        self.change(world_id, |count| {
            *count = count.saturating_sub(1);
            *count == 0
        })
    }

    /// 추적 중인데 접속자가 없다.
    pub fn is_absent(&self, world_id: &str) -> bool {
        self.counts
            .as_ref()
            .is_some_and(|counts| lock(counts).get(world_id).copied().unwrap_or(0) == 0)
    }

    fn change(&self, world_id: &str, apply: impl FnOnce(&mut usize) -> bool) -> bool {
        let Some(counts) = &self.counts else {
            return false;
        };
        apply(lock(counts).entry(world_id.to_owned()).or_default())
    }
}

fn lock(counts: &Mutex<HashMap<String, usize>>) -> MutexGuard<'_, HashMap<String, usize>> {
    counts
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
