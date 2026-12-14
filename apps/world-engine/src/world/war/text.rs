//! 단계 보고 한 줄: 서버 템플릿 문장 (해라체, 상태에 근거). 병력·전선 수치를 그대로 싣는다.

use living_world_domain::faction::Faction;
use living_world_domain::map::Region;
use living_world_rules::war::{WarOutcome, WarReport, WarStatus};

use super::constants::FRONT_PERMILLE_PER_PERCENT;
use crate::world::usecase::josa::{attach, eul_reul, i_ga, wa_gwa};

/// 문장에 쓸 이름들 (공격측·방어측 세력, 전장 지역).
pub(super) struct Scene<'a> {
    pub attacker: &'a Faction,
    pub defender: &'a Faction,
    pub region: &'a Region,
}

/// 보고 한 줄. `previous_front` 는 이 단계 전의 전선(천분율)이다.
pub(super) fn line(scene: &Scene<'_>, report: &WarReport, previous_front: i64) -> String {
    let attacker = &scene.attacker.name;
    let defender = &scene.defender.name;
    let region = &scene.region.name;
    let headline = match (report.status, report.outcome) {
        (WarStatus::Ended, Some(WarOutcome::DefenseHeld)) => format!(
            "{} {} 지켜 냈다",
            attach(defender, i_ga),
            attach(region, eul_reul)
        ),
        (WarStatus::Ended, Some(WarOutcome::Occupied)) => format!(
            "{} {} 함락했다",
            attach(attacker, i_ga),
            attach(region, eul_reul)
        ),
        (WarStatus::Ended, _) => format!(
            "{} {} {region}에서 싸움을 멈췄다",
            attach(attacker, wa_gwa),
            attach(defender, i_ga)
        ),
        _ if report.phase <= 1 => format!(
            "{} {} 공격했다",
            attach(attacker, i_ga),
            attach(region, eul_reul)
        ),
        _ if report.front > previous_front => {
            format!("{} {region}에서 전선을 밀어붙였다", attach(attacker, i_ga))
        }
        _ if report.front < previous_front => {
            format!(
                "{} {region}에서 반격해 전선을 되밀었다",
                attach(defender, i_ga)
            )
        }
        _ => format!("{region}에서 공방이 이어졌다"),
    };
    let [a, d] = &report.sides;
    let tail = if report.status == WarStatus::Ended {
        format!(" ({}단계 종결)", report.phase)
    } else {
        String::new()
    };
    format!(
        "{headline} — 전선 {}%, {attacker} {}명·{defender} {}명{tail}.",
        report.front / FRONT_PERMILLE_PER_PERCENT,
        a.troops,
        d.troops
    )
}
