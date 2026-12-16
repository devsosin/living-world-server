//! 규칙 기반 NPC 대화 (design/08·21, D-106 D): 템플릿 대화 트리를 따라가는 순수 상태기계.
//! 선택지는 서버 데이터에 있는 것만 고를 수 있고, 행동에 묶인 선택지는 호출자가 넘긴 "지금 허용된가" 판정을 통과해야 보인다.
//! 이 모듈은 상태를 바꾸지 않는다: 어떤 행동을 해야 하는지만 돌려주고, 확정은 엔진이 한다. 난수·시계를 쓰지 않으므로
//! 같은 NPC·같은 선택이면 항상 같은 결과다.

use living_world_domain::npc::{ChoiceAction, DialogueChoice, DialogueNode, NpcDef, START_NODE};
use thiserror::Error;

/// 선택이 거절된 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum DialogueError {
    #[error("대화 노드가 없다")]
    UnknownNode,
    #[error("그 선택지는 지금 고를 수 없다")]
    ChoiceNotOffered,
}

/// 선택 하나의 결과: 고른 선택지와, 이어질 노드 (없으면 대화가 끝난다).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Advance<'a> {
    pub choice: &'a DialogueChoice,
    pub next: Option<&'a DialogueNode>,
}

/// 대화를 시작하는 노드.
pub fn start(npc: &NpcDef) -> Option<&DialogueNode> {
    npc.node(START_NODE)
}

/// 노드에서 지금 보이는 선택지 (원래 순서). 행동에 묶인 선택지는 `allowed` 가 허용할 때만 보인다.
pub fn offered(
    node: &DialogueNode,
    allowed: impl Fn(&ChoiceAction) -> bool,
) -> Vec<&DialogueChoice> {
    node.choices
        .iter()
        .filter(|choice| choice.action.as_ref().is_none_or(&allowed))
        .collect()
}

/// `node_id` 에서 `choice_id` 를 고른다. 보이지 않는 선택지는 없는 것과 같다.
///
/// # Errors
/// 노드가 없거나 선택지가 없거나 지금 허용되지 않을 때.
pub fn advance<'a>(
    npc: &'a NpcDef,
    node_id: &str,
    choice_id: &str,
    allowed: impl Fn(&ChoiceAction) -> bool,
) -> Result<Advance<'a>, DialogueError> {
    let node = npc.node(node_id).ok_or(DialogueError::UnknownNode)?;
    let choice = offered(node, allowed)
        .into_iter()
        .find(|choice| choice.id == choice_id)
        .ok_or(DialogueError::ChoiceNotOffered)?;
    let next = match &choice.next {
        Some(next) => Some(npc.node(next).ok_or(DialogueError::UnknownNode)?),
        None => None,
    };
    Ok(Advance { choice, next })
}

#[cfg(test)]
mod tests;
