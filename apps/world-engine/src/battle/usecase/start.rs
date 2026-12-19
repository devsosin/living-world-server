//! 전투 시작: 규칙으로 전투를 만들고, 월드에 시작을 확정(멤버마다 이벤트·개인 시간 정지)한 뒤 틱 루프를 띄운다.
//! 조우에서 이 함수를 부르는 연결과 결과 반영은 server#13 이다.

use std::sync::Arc;

use living_world_protocol::{BattleStartInfo, ErrorCode};
use living_world_rules::battle::start_battle;
use living_world_storage::BattleRecordStore;
use tokio::sync::mpsc;

use super::reject::reject;
use crate::battle::constants::INBOX_CAPACITY;
use crate::battle::repository::{BattleHandle, BattleRegistry};
use crate::battle::session::{Context, spawn};
use crate::battle::types::StartBattle;
use crate::clock::Clock;
use crate::world::{Begun, WorldError, WorldStore, begin_battle};

/// 전투를 시작하고 `battle_started` 의 본문을 돌려준다 (tokio 런타임 안에서 부른다).
/// 멤버가 이미 전투 중이거나 참가자가 올바르지 않으면 거절한다.
pub(crate) async fn start(
    world_id: &str,
    store: &WorldStore,
    clock: Arc<dyn Clock>,
    registry: &BattleRegistry,
    records: Arc<dyn BattleRecordStore>,
    request: StartBattle,
) -> Result<BattleStartInfo, WorldError> {
    let StartBattle {
        setup,
        members,
        on_end,
    } = request;
    let seed_setup = setup.clone();
    let state = match start_battle(setup) {
        Ok(state) => state,
        Err(error) => return Err(reject(store, ErrorCode::InvalidAction, error.to_string()).await),
    };
    let info = BattleStartInfo::from(&state);
    let Begun { members, absent } =
        begin_battle(store, Arc::clone(&clock), info.clone(), members).await?;
    let (sender, inbox) = mpsc::channel(INBOX_CAPACITY);
    let handle = BattleHandle {
        battle_id: info.battle_id,
        members: members.clone(),
        inbox: sender,
    };
    if !registry.insert(world_id, handle) {
        // 월드가 전투 없음을 확인했는데 표에 남아 있다: 직전 전투가 아직 정리 중이다.
        return Err(reject(
            store,
            ErrorCode::InvalidAction,
            "이전 전투를 정리하는 중이다",
        )
        .await);
    }
    tracing::info!(
        world = world_id,
        rule_version = state.rule_version(),
        "전투 시작"
    );
    let context = Context {
        records,
        setup: seed_setup,
        world_id: world_id.to_owned(),
        store: store.clone(),
        clock,
        registry: registry.clone(),
        members,
        on_end,
    };
    // 접속을 추적하지 않는 레지스트리(직접 시작하는 시험)에서는 모두 접속 중으로 본다.
    let absent = if registry.tracks_presence() {
        absent
    } else {
        Vec::new()
    };
    spawn(state, &info, inbox, context, absent);
    Ok(info)
}
