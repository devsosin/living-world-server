//! 가입: 새 캐릭터를 정적 월드의 시작 상태로 만들어 명부에 더한다 (D-184). 시작 상태의 원본은 월드를 만들 때 한 번 떠 두고(`StartingKit`),
//! 가입은 그 문서의 번호·이름만 바꿔 쓴다. 저장은 월드 액터가 작업마다 하는 일이다 (소유 계정도 같은 저장에 실려 간다).

use std::sync::Arc;

use living_world_domain::EntityId;
use living_world_domain::ids::AccountId;
use living_world_domain::time::GameTime;

use super::doc::CharacterDoc;
use crate::world::repository::schedule_personal;
use crate::world::roster::{Personal, SignupError};
use crate::world::types::WorldState;
use crate::world::usecase::{backfill_codex, reconcile_offers};

/// 신규 캐릭터의 원본: 시작 상태에서 뜬 개인 상태 문서.
#[derive(Debug, Clone, Default)]
pub struct StartingKit(Option<Arc<CharacterDoc>>);

impl StartingKit {
    /// 막 만든 시작 상태(`template`)에서 뜬다.
    pub fn of(template: &WorldState) -> StartingKit {
        StartingKit(Some(Arc::new(CharacterDoc::of(template.personal_ref()))))
    }
}

/// 가입하지 못하는 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnrollError {
    /// 가입이 닫혔거나 정원이 찼다.
    Signup(SignupError),
    /// 이미 쓰는 이름이다 (파티 초대가 이름으로 사람을 찾는다).
    NameTaken,
    /// 시작 상태의 원본이 없다 (월드를 `initial_state` 로 만들지 않았다).
    NoStartingKit,
}

impl WorldState {
    /// `owner` 의 새 캐릭터를 시작 상태로 더하고 번호를 돌려준다. 정원·스위치를 `admit_new` 가 본다.
    /// 시계(`now`)는 호출한 쪽이 준다: 체력·스태미나 기준과 개인 주기 작업이 이 시각에서 시작한다.
    ///
    /// # Errors
    /// 가입이 닫혔거나 정원이 찼을 때, 이름이 겹칠 때.
    pub fn enroll(
        &mut self,
        name: &str,
        owner: AccountId,
        now: GameTime,
    ) -> Result<u64, EnrollError> {
        if self.character_named(name).is_some() {
            return Err(EnrollError::NameTaken);
        }
        let id = EntityId(self.last_entity + 1);
        let doc = self
            .starting
            .0
            .as_deref()
            .ok_or(EnrollError::NoStartingKit)?
            .clone()
            .into_new(id, name);
        let personal = Personal::blank(doc.character.clone(), now);
        if !self
            .admit_new(personal, Some(owner))
            .map_err(EnrollError::Signup)?
        {
            // 번호가 겹치는 것은 번호 발급이 어긋났다는 뜻이다: 더하지 않는다.
            return Err(EnrollError::NameTaken);
        }
        self.last_entity = id.0;
        self.with_character(id.0, |state| {
            doc.apply(state, now, Vec::new(), 0);
            state.stamina_mark = now;
            state.vitals_mark = now;
            schedule_personal(&mut state.jobs, now, now);
            backfill_codex(state);
            reconcile_offers(state);
        });
        Ok(id.0)
    }
}
