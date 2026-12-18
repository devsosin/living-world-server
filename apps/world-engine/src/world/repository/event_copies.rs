//! 월드 사건의 사본 장부: 월드 사건은 캐릭터마다 자기 로그에 자기 순번으로 한 번씩 남는다 (`emit_world`).
//! AI 연출은 한 사건에 한 번 오므로(기준은 한 캐릭터의 순번) 같은 사건의 다른 사본을 이 장부로 찾아 모두에 입힌다.
//! 최근 사건만 둔다 (오래된 사건의 서술은 오지 않는다). 저장하지 않는다: 입힌 서술은 사본마다 상태 문서에 저장된다.

use std::collections::VecDeque;

use living_world_protocol::EventSeq;

/// 기억할 사건 수.
const REMEMBERED: usize = 256;

/// 같은 사건의 사본 (캐릭터 번호, 그 캐릭터 로그의 순번).
type Copies = Vec<(u64, EventSeq)>;

#[derive(Debug, Default)]
pub struct EventCopies {
    recent: VecDeque<Copies>,
}

impl EventCopies {
    /// 같은 사건의 사본들을 적는다 (사본이 둘 미만이면 적을 것이 없다).
    pub fn record(&mut self, copies: Copies) {
        if copies.len() < 2 {
            return;
        }
        if self.recent.len() == REMEMBERED {
            self.recent.pop_front();
        }
        self.recent.push_back(copies);
    }

    /// `(character, seq)` 사본이 속한 사건의 모든 사본 (자기 자신 포함). 장부에 없으면 자기 자신뿐이다.
    pub fn of(&self, character: u64, seq: EventSeq) -> Copies {
        self.recent
            .iter()
            .rev()
            .find(|copies| copies.contains(&(character, seq)))
            .cloned()
            .unwrap_or_else(|| vec![(character, seq)])
    }
}
