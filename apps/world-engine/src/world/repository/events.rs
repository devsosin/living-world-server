//! 확정 이벤트 로그. WebSocket(server#12)은 `since` 로 놓친 이벤트를 받고 `subscribe` 로 새 이벤트를 받는다.

use std::collections::VecDeque;

use living_world_protocol::{
    DialogueText, EventBody, EventSeq, EventStaging, LineSource, StateVersion, WorldEvent,
};
use tokio::sync::broadcast;

use crate::world::constants::{EVENT_CHANNEL_CAPACITY, EVENT_LOG_LIMIT, REPLAY_LIMIT};

/// 순번이 붙은 이벤트의 추가 전용 기록.
#[derive(Debug)]
pub struct EventLog {
    events: VecDeque<WorldEvent>,
    last_seq: EventSeq,
    channel: broadcast::Sender<WorldEvent>,
}

impl EventLog {
    pub fn new() -> EventLog {
        let (channel, _) = broadcast::channel(EVENT_CHANNEL_CAPACITY);
        EventLog {
            events: VecDeque::new(),
            last_seq: EventSeq(0),
            channel,
        }
    }

    /// 확정된 상태 변경의 이벤트를 다음 순번으로 기록하고 구독자에게 알린다.
    pub fn append(
        &mut self,
        state_version: StateVersion,
        text: String,
        body: EventBody,
    ) -> &WorldEvent {
        self.last_seq = EventSeq(self.last_seq.0 + 1);
        let staging = Some(template_staging(&text));
        let event = WorldEvent {
            seq: self.last_seq,
            state_version,
            text,
            staging,
            body,
        };
        // 구독자가 없으면 보낼 곳이 없을 뿐이다.
        let _ = self.channel.send(event.clone());
        if self.events.len() == EVENT_LOG_LIMIT {
            self.events.pop_front();
        }
        self.events.push_back(event);
        &self.events[self.events.len() - 1]
    }

    /// 이미 기록된 이벤트의 연출 서술을 바꾼다 (AI 서술이 늦게 도착했을 때, SRV-71). 사실 필드·`text` 는 건드리지 않는다.
    /// 이 함수는 구독자에게 보내지 않는다: 라이브 구독자에게는 호출한 쪽(`usecase::staging`)이 `staging_updated` 를 따로 낸다(D-119). 이벤트가 로그에 없으면 `None`.
    pub fn restage(&mut self, seq: EventSeq, staging: EventStaging) -> Option<&WorldEvent> {
        let event = self.events.iter_mut().find(|event| event.seq == seq)?;
        if staging.source == LineSource::Ai
            && let EventBody::DialogueLine { line, .. } = &mut event.body
        {
            // NPC 대사는 본문의 `line` 도 AI 대사로 바꾼다 (본문 `line` 은 서술일 뿐 사실이 아니다: 선택지·행동은 그대로).
            *line = DialogueText {
                text: staging.text.clone(),
                source: LineSource::Ai,
            };
        }
        event.staging = Some(staging);
        Some(&*event)
    }

    /// 템플릿이 아닌(AI) 서술만 순번과 함께: 상태 문서에 저장해 재시작 뒤에도 같은 `source` 로 되살린다 (#329).
    pub fn ai_stagings(&self) -> Vec<(EventSeq, EventStaging)> {
        self.events
            .iter()
            .filter_map(|event| {
                event
                    .staging
                    .clone()
                    .filter(|staging| staging.source != LineSource::Template)
                    .map(|staging| (event.seq, staging))
            })
            .collect()
    }

    /// 저장해 둔 AI 서술을 되살린 이벤트에 다시 입힌다 (로그에 없는 순번은 건너뛴다).
    pub fn apply_stagings(&mut self, stagings: impl IntoIterator<Item = (EventSeq, EventStaging)>) {
        for (seq, staging) in stagings {
            self.restage(seq, staging);
        }
    }

    /// 순번으로 이벤트 하나 (로그에 남아 있을 때).
    pub fn get(&self, seq: EventSeq) -> Option<&WorldEvent> {
        self.events.iter().rev().find(|event| event.seq == seq)
    }

    /// 마지막 이벤트 순번 (이벤트가 없으면 0).
    pub fn last_seq(&self) -> EventSeq {
        self.last_seq
    }

    /// `after` 보다 큰 순번의 이벤트들 (오래된 것이 잘려 나갔을 수 있다).
    pub fn since(&self, after: EventSeq) -> Vec<WorldEvent> {
        let mut newer: Vec<WorldEvent> = self
            .events
            .iter()
            .rev()
            .take_while(|event| event.seq > after)
            .cloned()
            .collect();
        newer.reverse();
        newer
    }

    /// 저장소에서 읽은 이벤트(순번 순)로 로그를 되살린다. `last_seq` 는 저장본이 가리키는 마지막 순번이며
    /// 이벤트가 더 뒤까지 있으면 그쪽을 따른다. 오래된 것은 `EVENT_LOG_LIMIT` 만큼만 남긴다.
    pub fn restore(events: Vec<WorldEvent>, last_seq: EventSeq) -> EventLog {
        let mut log = EventLog::new();
        let skip = events.len().saturating_sub(EVENT_LOG_LIMIT);
        log.last_seq = events
            .last()
            .map_or(last_seq, |event| event.seq.max(last_seq));
        log.events = events
            .into_iter()
            .skip(skip)
            .map(with_template_staging)
            .collect();
        log
    }

    /// `after` 이후 이벤트를 빠짐없이 (순번이 이어지게) 돌려준다. 클라이언트가 서버보다 앞서 있거나,
    /// 놓친 이벤트가 `REPLAY_LIMIT` 보다 많거나 이미 잘려 나갔으면 `None` (스냅샷으로 복구).
    pub fn replay_after(&self, after: EventSeq) -> Option<Vec<WorldEvent>> {
        if after > self.last_seq || self.last_seq.0 - after.0 > REPLAY_LIMIT {
            return None;
        }
        let missed = self.since(after);
        let contiguous = missed
            .first()
            .is_none_or(|first| first.seq.0 == after.0 + 1);
        contiguous.then_some(missed)
    }

    /// 최신순 한 쪽: `before` 보다 작은 순번 중 가장 큰 `limit` 개. 두 번째 값은 더 오래된 이벤트가
    /// 남아 있을 때 다음 쪽 `before_seq`(이 쪽의 가장 오래된 순번)다. 로그를 바꾸지 않는다.
    pub fn page(
        &self,
        before: Option<EventSeq>,
        limit: usize,
    ) -> (Vec<WorldEvent>, Option<EventSeq>) {
        let mut older = self
            .events
            .iter()
            .rev()
            .filter(|event| before.is_none_or(|before| event.seq < before));
        let events: Vec<WorldEvent> = older.by_ref().take(limit).cloned().collect();
        let next = older.next().and(events.last().map(|event| event.seq));
        (events, next)
    }

    /// 앞으로 기록될 이벤트의 구독.
    pub fn subscribe(&self) -> broadcast::Receiver<WorldEvent> {
        self.channel.subscribe()
    }
}

impl Default for EventLog {
    fn default() -> EventLog {
        EventLog::new()
    }
}

/// 템플릿 문장 그대로의 연출 서술 (AI 가 꺼져 있거나 늦을 때의 폴백이자 기본).
fn template_staging(text: &str) -> EventStaging {
    EventStaging {
        text: text.to_owned(),
        source: LineSource::Template,
    }
}

/// 저장소에는 `staging` 이 없다(본문·`text` 만 저장): 되살린 이벤트는 `text` 로 템플릿 서술을 채운다.
fn with_template_staging(mut event: WorldEvent) -> WorldEvent {
    if event.staging.is_none() {
        event.staging = Some(template_staging(&event.text));
    }
    event
}
