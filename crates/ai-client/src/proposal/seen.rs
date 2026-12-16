//! 이미 평가한 제안 ID (멱등): 같은 ID 를 다시 제출하면 거부한다. 최근 것만 기억한다.

use std::collections::{HashSet, VecDeque};

/// 기억하는 제안 ID 수.
const SEEN_LIMIT: usize = 1_000;

/// 평가한 제안 ID 장부.
#[derive(Debug, Default)]
pub struct SeenProposals {
    ids: HashSet<String>,
    order: VecDeque<String>,
}

impl SeenProposals {
    pub fn new() -> SeenProposals {
        SeenProposals::default()
    }

    /// 처음 보는 ID 면 기억하고 `true`, 이미 있으면 `false`.
    pub fn first_time(&mut self, id: &str) -> bool {
        if !self.ids.insert(id.to_owned()) {
            return false;
        }
        self.order.push_back(id.to_owned());
        if self.order.len() > SEEN_LIMIT
            && let Some(oldest) = self.order.pop_front()
        {
            self.ids.remove(&oldest);
        }
        true
    }
}
