//! 주변 갱신 발행 장부: 비버전 메시지(`nearby_updated`)의 채널과 묶음 규칙 (게임 시간 기준 10분에 1회).
//! 요청은 쌓아 두었다가 액터 작업이 끝날 때 한 번만 보낸다 (따라잡기 중 폭주를 막는다).

use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};
use living_world_protocol::NearbyMessage;
use tokio::sync::broadcast;

use crate::world::constants::{NEARBY_CHANNEL_CAPACITY, NEARBY_INTERVAL_MINUTES};

/// 발행 요청의 긴급도.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Urgency {
    /// 주기 갱신: 직전 발행 후 10 게임분이 지나야 나간다.
    Periodic,
    /// 이동 시작·정지·접촉 종료: 즉시 1회.
    Immediate,
}

/// 주변 갱신 채널과 발행 기록.
#[derive(Debug)]
pub struct NearbyBus {
    channel: broadcast::Sender<NearbyMessage>,
    last_sent: Option<GameTime>,
    pending: Option<Urgency>,
}

impl NearbyBus {
    pub fn new() -> NearbyBus {
        NearbyBus {
            channel: broadcast::channel(NEARBY_CHANNEL_CAPACITY).0,
            last_sent: None,
            pending: None,
        }
    }

    /// 갱신을 요청한다. `immediate` 면 묶음 간격과 상관없이 보낸다. 여러 번 요청해도 한 번만 나간다.
    pub fn request(&mut self, immediate: bool) {
        let urgency = if immediate {
            Urgency::Immediate
        } else {
            Urgency::Periodic
        };
        self.pending = self.pending.max(Some(urgency));
    }

    /// 지금 보낼 차례인가. 요청이 없으면 아니다. 보내지 않기로 한 요청은 버린다 (`due` 가 아닐 때도).
    pub fn take_due(&mut self, now: GameTime) -> bool {
        let Some(urgency) = self.pending.take() else {
            return false;
        };
        urgency == Urgency::Immediate
            || self
                .last_sent
                .is_none_or(|sent| now.0 >= sent.0 + NEARBY_INTERVAL_MINUTES * SECONDS_PER_MINUTE)
    }

    /// 다음에 보낼 수 있는 시각 (직전 발행 + 간격). 아직 한 번도 보내지 않았으면 `None`.
    pub fn next_allowed(&self) -> Option<GameTime> {
        self.last_sent
            .map(|sent| GameTime(sent.0 + NEARBY_INTERVAL_MINUTES * SECONDS_PER_MINUTE))
    }

    /// 보낸 적이 없을 때 `now` 를 기준 시각으로 삼는다 (접속 때 스냅샷이 첫 목록이다). 보내지는 않는다.
    pub fn anchor(&mut self, now: GameTime) {
        self.last_sent.get_or_insert(now);
    }

    /// 요청을 버린다 (전투 중에는 보내지 않는다).
    pub fn discard(&mut self) {
        self.pending = None;
    }

    /// 메시지를 구독자에게 보내고 발행 시각을 기록한다 (`seq`·`state_version` 없음, 재전송 없음).
    pub fn publish(&mut self, message: NearbyMessage, now: GameTime) {
        self.last_sent = Some(now);
        // 구독자가 없으면 보낼 곳이 없을 뿐이다.
        let _ = self.channel.send(message);
    }

    /// 앞으로 나가는 주변 갱신의 구독.
    pub fn subscribe(&self) -> broadcast::Receiver<NearbyMessage> {
        self.channel.subscribe()
    }
}

impl Default for NearbyBus {
    fn default() -> NearbyBus {
        NearbyBus::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: u64 = SECONDS_PER_MINUTE;

    fn due(bus: &mut NearbyBus, at: u64) -> bool {
        bus.take_due(GameTime(at * MINUTE))
    }

    fn view_message(at: u64) -> NearbyMessage {
        NearbyMessage::NearbyUpdated(living_world_protocol::NearbyView {
            radius_km: 5.0,
            entries: Vec::new(),
            as_of_seconds: GameTime(at * MINUTE),
        })
    }

    #[test]
    fn nothing_is_sent_without_a_request() {
        assert!(!due(&mut NearbyBus::new(), 100));
    }

    #[test]
    fn periodic_requests_wait_ten_game_minutes() {
        let mut bus = NearbyBus::new();
        bus.request(false);
        assert!(due(&mut bus, 100));
        bus.publish(view_message(100), GameTime(100 * MINUTE));
        bus.request(false);
        assert!(!due(&mut bus, 109));
        bus.request(false);
        assert!(due(&mut bus, 110));
    }

    #[test]
    fn immediate_requests_ignore_the_interval() {
        let mut bus = NearbyBus::new();
        bus.publish(view_message(100), GameTime(100 * MINUTE));
        bus.request(false);
        bus.request(true);
        assert!(due(&mut bus, 101));
    }

    #[test]
    fn many_requests_collapse_into_one() {
        let mut bus = NearbyBus::new();
        for _ in 0..5 {
            bus.request(false);
        }
        assert!(due(&mut bus, 100));
        assert!(!due(&mut bus, 100));
    }
}
