//! 테스트 공용: 수동 시계 위의 월드 하나와 전투 설정.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::time::GameTime;
use living_world_domain::unit::Tactic;
use living_world_protocol::{BattleFrame, BattleMessage, BattleStartInfo};
use living_world_rules::battle::{BattleId, BattleParticipant, BattleSetup, Bounty, Side};
use tokio::sync::broadcast;
use tokio::time::sleep;

use crate::app::AppState;
use crate::battle::{BattleReport, StartBattle};
use crate::clock::{ManualTime, ScaledClock};
use crate::world::{BattleCast, DEV_WORLD_ID, WorldState};
use crate::world::{Personal, Roster};
use crate::world::{WorldStore, builtin_state};

pub(super) const START: u64 = 63_189_600;
pub(super) const TICK: Duration = Duration::from_millis(200);
pub(super) const PLAYER: EntityId = EntityId(1);
pub(super) const ENEMY: EntityId = EntityId(2);

/// 같은 월드의 캐릭터 셋 (소유 없음): 앞의 둘이 공동 전투를 치르고 셋째는 밖에 있다.
pub(super) const JOINT_CHARACTERS: [u64; 3] = [3_000_001, 3_000_002, 3_000_003];

pub(super) type Captured = Arc<Mutex<Option<BattleReport>>>;

pub(super) struct Rig {
    pub app: AppState,
    pub clock: Arc<ScaledClock>,
    pub time: Arc<ManualTime>,
    pub frames: broadcast::Receiver<BattleCast>,
}

impl Rig {
    pub async fn start(&self, seed: u64) -> BattleStartInfo {
        self.app
            .start_battle(DEV_WORLD_ID, StartBattle::new(setup(seed)))
            .await
            .unwrap()
    }

    /// 종료 훅이 기록을 `Captured` 에 담아 두는 시작.
    pub async fn start_capturing(&self, seed: u64) -> Captured {
        let captured: Captured = Arc::default();
        let slot = Arc::clone(&captured);
        let request = StartBattle::new(setup(seed)).on_end(Box::new(move |_, report| {
            *slot.lock().unwrap() = Some(report.clone());
        }));
        self.app.start_battle(DEV_WORLD_ID, request).await.unwrap();
        captured
    }

    /// 틱 `n` 개 분량의 가짜 시간을 흘린다 (틱 경계와 겹치지 않게 사분의 일 틱 어긋나게 끝낸다).
    pub async fn ticks(&self, n: u32) {
        sleep(TICK * n + TICK / 4).await;
    }

    /// 지금까지 받은 프레임.
    pub fn drain(&mut self) -> Vec<BattleFrame> {
        let mut frames = Vec::new();
        while let Ok(cast) = self.frames.try_recv() {
            if let BattleMessage::BattleFrame(frame) = cast.message {
                frames.push(frame);
            }
        }
        frames
    }

    pub async fn world<R: Send + 'static>(
        &self,
        read: impl FnOnce(&mut WorldState) -> R + Send + 'static,
    ) -> R {
        self.app
            .world(DEV_WORLD_ID)
            .unwrap()
            .run(read)
            .await
            .unwrap()
    }
}

/// 오래 끄는 일대일 (상대가 단단해 틱 상한 쪽으로 간다).
pub(super) fn setup(seed: u64) -> BattleSetup {
    BattleSetup::new(
        BattleId(7),
        seed,
        vec![
            unit(PLAYER, Side::Allied, true, stats(400, 5)),
            unit(ENEMY, Side::Hostile, false, stats(900, 3)),
        ],
    )
}

fn stats(max_hp: u32, attack: u32) -> Attributes {
    Attributes {
        max_hp,
        max_mp: 30,
        attack,
        defense: 2,
        accuracy: 10,
        evasion: 0,
    }
}

fn unit(id: EntityId, side: Side, player: bool, s: Attributes) -> BattleParticipant {
    BattleParticipant {
        id,
        side,
        is_player_character: player,
        stats: s,
        hp: s.max_hp,
        mp: s.max_mp,
        tactic: Tactic::default(),
        tame: None,
        taming_skill: 0,
        bounty: Bounty::default(),
    }
}

/// 월드 하나 (구독자 하나가 붙은 상태).
pub(super) fn rig() -> Rig {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(START), 6.0));
    let app = AppState::dev(clock.clone()).unwrap();
    rig_with(time, clock, app)
}

/// 접속자 수를 추적하는 월드 (`playable`): 접속자가 없으면 전투가 자동 조종으로 돈다.
pub(super) fn tracked_rig() -> Rig {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(START), 6.0));
    let app = AppState::playable(clock.clone(), Some(1)).unwrap();
    rig_with(time, clock, app)
}

fn rig_with(time: Arc<ManualTime>, clock: Arc<ScaledClock>, app: AppState) -> Rig {
    let frames = app.world(DEV_WORLD_ID).unwrap().subscribe_battle();
    Rig {
        app,
        clock,
        time,
        frames,
    }
}

/// `setup` 과 같되 플레이어 캐릭터 ID 를 월드의 캐릭터로 바꾼다 (다시 보기 기록의 소유 확인에 쓰인다).
pub(super) fn setup_for(player: EntityId, seed: u64) -> BattleSetup {
    let mut setup = setup(seed);
    for participant in &mut setup.participants {
        if participant.id == PLAYER {
            participant.id = player;
        }
    }
    setup
}

/// 캐릭터가 셋인 월드 (접속은 추적하지 않아 시작할 때 모두 직접 조종이다).
pub(super) fn joint_rig() -> Rig {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(START), 6.0));
    let mut state = builtin_state().unwrap();
    state.character.id = EntityId(JOINT_CHARACTERS[0]);
    state.roster = Roster::new(JOINT_CHARACTERS[0]);
    state.roster.set_owner(JOINT_CHARACTERS[0], None);
    for id in &JOINT_CHARACTERS[1..] {
        let mut other = builtin_state().unwrap();
        other.character.id = EntityId(*id);
        other.character.name = format!("동료{id}");
        assert!(state.admit(Personal::of(other), None));
    }
    let store = WorldStore::spawn(state);
    let worlds = HashMap::from([(DEV_WORLD_ID.to_owned(), store)]);
    let app = AppState::new(worlds, clock.clone());
    rig_with(time, clock, app)
}

/// 두 캐릭터가 같은 편에서 오래 끄는 적 하나와 싸운다 (전투 번호 `id`, 적 ID `foe`).
pub(super) fn joint_setup(id: u64, players: &[u64], foe: u64) -> BattleSetup {
    let mut parts: Vec<_> = players
        .iter()
        .map(|&player| unit(EntityId(player), Side::Allied, true, stats(400, 5)))
        .collect();
    parts.push(unit(EntityId(foe), Side::Hostile, false, stats(900, 3)));
    BattleSetup::new(BattleId(id), 11, parts)
}
