//! 멱등 키 기록: 같은 키·같은 요청이면 첫 응답, 같은 키·다른 요청이면 충돌.

use std::collections::{HashMap, VecDeque};

use living_world_protocol::{ActionAccepted, ActionRequest, IdempotencyKey};

use crate::world::constants::IDEMPOTENCY_LIMIT;

/// 키 조회 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    /// 처음 보는 키.
    Miss,
    /// 같은 요청의 재전송: 저장된 첫 응답.
    Replay(ActionAccepted),
    /// 같은 키로 온 다른 요청.
    Conflict,
}

#[derive(Debug)]
struct Entry {
    request: ActionRequest,
    response: ActionAccepted,
}

/// 수락된 요청의 키와 응답. 거절은 상태를 바꾸지 않으므로 남기지 않는다.
#[derive(Debug, Default)]
pub struct IdempotencyLog {
    entries: HashMap<IdempotencyKey, Entry>,
    order: VecDeque<IdempotencyKey>,
}

impl IdempotencyLog {
    pub fn new() -> IdempotencyLog {
        IdempotencyLog::default()
    }

    pub fn lookup(&self, request: &ActionRequest) -> Lookup {
        match self.entries.get(&request.idempotency_key) {
            None => Lookup::Miss,
            Some(entry) if entry.request == *request => Lookup::Replay(entry.response.clone()),
            Some(_) => Lookup::Conflict,
        }
    }

    /// 수락된 응답을 기록한다. 한도를 넘으면 가장 오래된 키부터 잊는다.
    pub fn record(&mut self, request: ActionRequest, response: ActionAccepted) {
        let key = request.idempotency_key.clone();
        if self.order.len() == IDEMPOTENCY_LIMIT
            && let Some(oldest) = self.order.pop_front()
        {
            self.entries.remove(&oldest);
        }
        self.order.push_back(key.clone());
        self.entries.insert(key, Entry { request, response });
    }
}
