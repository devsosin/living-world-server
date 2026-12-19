//! 로그에 남는 명령: 적용 틱, 낸 플레이어, 명령. 재생은 이 로그만으로 같은 전투를 만든다.
//! 플레이어가 하나인 전투는 낸 사람이 정해져 있어 `actor` 를 비우고, 옛 기록과 같은 모양 `[틱, 명령]` 으로 직렬화한다.
//! 플레이어가 여럿(공동 전투, D-188)이면 `actor` 가 그 캐릭터이고 `[틱, 명령, 캐릭터]` 로 직렬화한다.

use living_world_domain::EntityId;

use super::input::BattleCommand;
use super::types::Tick;

/// 로그의 명령 한 건.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(from = "Wire", into = "Wire")]
pub struct LoggedCommand {
    pub tick: Tick,
    /// 명령을 낸 플레이어 캐릭터. 비우면 전투의 (유일한) 플레이어 캐릭터다.
    pub actor: Option<EntityId>,
    pub command: BattleCommand,
}

impl LoggedCommand {
    /// 플레이어가 하나인 전투의 명령.
    pub fn solo(tick: Tick, command: BattleCommand) -> LoggedCommand {
        LoggedCommand {
            tick,
            actor: None,
            command,
        }
    }

    /// 플레이어 `actor` 가 낸 명령.
    pub fn by(actor: EntityId, tick: Tick, command: BattleCommand) -> LoggedCommand {
        LoggedCommand {
            tick,
            actor: Some(actor),
            command,
        }
    }
}

impl From<(Tick, BattleCommand)> for LoggedCommand {
    fn from((tick, command): (Tick, BattleCommand)) -> LoggedCommand {
        LoggedCommand::solo(tick, command)
    }
}

impl From<Wire> for LoggedCommand {
    fn from(wire: Wire) -> LoggedCommand {
        match wire {
            Wire::Solo(tick, command) => LoggedCommand::solo(tick, command),
            Wire::By(tick, command, actor) => LoggedCommand::by(actor, tick, command),
        }
    }
}

/// 직렬화 모양. 길이로 구분하므로 `untagged` 다 (JSON 배열).
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
enum Wire {
    Solo(Tick, BattleCommand),
    By(Tick, BattleCommand, EntityId),
}

impl From<LoggedCommand> for Wire {
    fn from(logged: LoggedCommand) -> Wire {
        match logged.actor {
            None => Wire::Solo(logged.tick, logged.command),
            Some(actor) => Wire::By(logged.tick, logged.command, actor),
        }
    }
}
