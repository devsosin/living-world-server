//! 캐릭터의 연결 장부 (D-183): 캐릭터마다 열린 연결 수와, 가장 최근 연결이 이전 연결을 밀어냈다는 신호.
//! 접속 상태(파티 오프라인 타이머)는 이 수 하나만 따른다: 첫 연결이 열릴 때·마지막 연결이 닫힐 때만 바뀐다.
//! 한 캐릭터에 활성 연결은 하나라 새 연결이 열리면 이전 연결은 `Lease::superseded` 로 그 사실을 알고 스스로 닫는다.
//! 교체 중에는 새 연결이 먼저 열리고 이전 연결이 나중에 닫히므로 수가 잠깐 둘이 되어도 오프라인으로 잘못 보이지 않는다.

use tokio::sync::watch;

/// 캐릭터 한 명의 연결 장부.
#[derive(Debug)]
pub(super) struct Link {
    count: u32,
    /// 가장 최근에 열린 연결의 세대. 새 연결이 열릴 때마다 오른다.
    newest: watch::Sender<u64>,
}

impl Link {
    pub(super) fn new() -> Link {
        Link {
            count: 0,
            newest: watch::channel(0).0,
        }
    }

    /// 연결 하나를 더한다. 이 캐릭터의 첫 연결이면 `first`.
    pub(super) fn open(&mut self) -> Attach {
        self.count += 1;
        let mut generation = 0;
        self.newest.send_modify(|newest| {
            *newest += 1;
            generation = *newest;
        });
        Attach {
            first: self.count == 1,
            lease: Lease {
                generation,
                newest: self.newest.subscribe(),
            },
        }
    }

    /// 연결 하나를 뺀다. 마지막 연결이었으면 `true` (장부를 지워도 된다).
    pub(super) fn close(&mut self) -> bool {
        self.count = self.count.saturating_sub(1);
        self.count == 0
    }
}

/// `Roster::connect` 의 결과.
#[derive(Debug)]
pub struct Attach {
    /// 이 캐릭터의 첫 연결이다 (파티원에게 접속으로 보인다).
    pub first: bool,
    pub lease: Lease,
}

/// 연결 하나가 쥐는 자리표. 더 새 연결이 열리면 `superseded` 가 끝난다.
#[derive(Debug)]
pub struct Lease {
    generation: u64,
    newest: watch::Receiver<u64>,
}

impl Lease {
    /// 더 새 연결이 이 캐릭터를 이어받을 때까지 기다린다 (취소해도 안전하다).
    pub async fn superseded(&mut self) {
        let generation = self.generation;
        // 장부가 사라졌다면(월드가 내려갔다면) 이 연결도 더 이어갈 이유가 없다.
        let _ = self.newest.wait_for(|newest| *newest > generation).await;
    }
}
