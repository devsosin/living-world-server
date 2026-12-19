//! 뉴스 한 줄: 해라체 과거형, 구체적이고 상태에 근거한 문장 (조사는 받침으로 고른다).

use living_world_domain::event::{ContributionKind, EventOutcome, WorldEvent, template};
use living_world_domain::faction::Faction;
use living_world_domain::ids::{FactionId, RegionId};
use living_world_domain::map::Region;
use living_world_protocol::ChiefActionKind;
use living_world_rules::war::WarOutcome;

use crate::world::usecase::josa::{attach, eul_reul, euro, i_ga, wa_gwa};

/// 이름 찾기용 참조.
#[derive(Debug, Clone, Copy)]
pub(super) struct Names<'a> {
    pub regions: &'a [Region],
    pub factions: &'a [Faction],
}

impl Names<'_> {
    pub fn region(&self, id: &RegionId) -> String {
        self.regions
            .iter()
            .find(|r| &r.id == id)
            .map_or_else(|| id.0.clone(), |r| r.name.clone())
    }

    pub fn faction(&self, id: &FactionId) -> String {
        self.faction_ref(id)
            .map_or_else(|| id.0.clone(), |f| f.name.clone())
    }

    fn faction_ref(&self, id: &FactionId) -> Option<&Faction> {
        self.factions.iter().find(|f| &f.id == id)
    }
}

/// 사건이 시작됐을 때의 뉴스. 시작 시점의 세력 자원·경비 같은 상태를 문장에 담는다.
pub(super) fn started(names: Names<'_>, event: &WorldEvent, garrison: u32) -> String {
    let region = names.region(&event.region);
    let first = event.factions.first();
    let who = first.map_or_else(String::new, |id| names.faction(id));
    let (food, troops) = first
        .and_then(|id| names.faction_ref(id))
        .map_or((0, 0), |f| (f.resources.food, f.resources.troops));
    match event.template.0.as_str() {
        "orc_food_shortage" => format!(
            "{who}의 식량이 병력 {troops}명에 못 미치는 {food}까지 줄어 {region}에 식량난이 닥쳤다."
        ),
        "scout_patrol" => format!(
            "{region} 국경에서 수상한 발자국이 잇따라 발견되어 {} 정찰대를 구했다.",
            attach(&who, i_ga)
        ),
        "monster_surge" => {
            format!("{region}에 경비병이 {garrison}명뿐인 틈을 타 몬스터가 불어났다.")
        }
        "supply_shortage" => format!(
            "{who}의 식량이 병력 {troops}명에 못 미치는 {food}까지 줄어 마을들이 보급을 호소했다."
        ),
        "trade_route_closed" => format!("{region}의 교역로가 막혀 상인들의 발이 묶였다."),
        "wounded_traveler" => format!("{region}의 길가에서 부상자가 발견되었다."),
        "orc_scout_party" => format!("{who}의 정찰대가 {region}에 모습을 드러냈다."),
        "orc_guard_attack" => {
            format!("{who} 정찰대가 {region}의 경비대를 습격했다. 위험도가 올랐다.")
        }
        "orc_border_pressure" => format!("{region} 국경이 긴장되어 교역로 통행이 제한되었다."),
        "orc_border_conflict" => {
            let other = event
                .factions
                .get(1)
                .map_or_else(|| "왕국".to_owned(), |id| names.faction(id));
            format!(
                "{} {} {} 두고 국경전에 들어갔다.",
                attach(&who, wa_gwa),
                attach(&other, i_ga),
                attach(&region, eul_reul)
            )
        }
        other => format!("{region}에서 {other} 사건이 시작되었다."),
    }
}

/// 사건이 끝났을 때의 뉴스.
pub(super) fn resolved(
    names: Names<'_>,
    event: &WorldEvent,
    outcome: EventOutcome,
    conflict: Option<WarOutcome>,
) -> String {
    let region = names.region(&event.region);
    let who = event
        .factions
        .first()
        .map_or_else(String::new, |id| names.faction(id));
    let defender = event
        .factions
        .get(1)
        .map_or_else(|| "방어측".to_owned(), |id| names.faction(id));
    let success = outcome == EventOutcome::Success;
    match (event.template.0.as_str(), conflict) {
        (_, Some(WarOutcome::DefenseHeld)) => {
            format!("{} {}의 방어에 성공했다.", attach(&defender, i_ga), region)
        }
        (_, Some(WarOutcome::Occupied)) => {
            format!(
                "{} {} 점령했다.",
                attach(&who, i_ga),
                attach(&region, eul_reul)
            )
        }
        (_, Some(WarOutcome::Truce)) => format!(
            "{} {} {region}에서 휴전에 합의했다.",
            attach(&who, wa_gwa),
            attach(&defender, i_ga)
        ),
        ("orc_food_shortage", _) if success => format!("{who}의 식량난이 해소되었다."),
        ("orc_food_shortage", _) => {
            format!("{who}의 식량난이 풀리지 않아 정찰대가 국경으로 향했다.")
        }
        ("orc_scout_party", _) if success => {
            format!("{region}에 나타난 {who}의 정찰대가 격퇴되었다.")
        }
        ("orc_scout_party", _) => format!("{who}의 정찰대가 {region}에서 물러가지 않았다."),
        ("orc_guard_attack", _) if success => format!("{region}의 경비대가 습격을 막아 냈다."),
        ("orc_guard_attack", _) => format!("{region}의 경비대가 습격에 무너졌다."),
        ("orc_border_pressure", _) => format!("{region} 국경의 긴장이 국경전으로 번졌다."),
        ("scout_patrol", _) if success => {
            format!("{region} 국경 정찰이 끝나 수상한 움직임의 정체가 밝혀졌다.")
        }
        ("scout_patrol", _) => format!("{region} 국경 정찰 요청이 응답 없이 마감되었다."),
        ("supply_shortage", _) if success => format!("{region}에 보급이 닿아 식량난이 가라앉았다."),
        ("supply_shortage", _) => format!("{region}의 보급 요청이 채워지지 못한 채 마감되었다."),
        ("monster_surge", _) if success => {
            format!("{region}의 몬스터 무리가 토벌되어 길이 다시 열렸다.")
        }
        ("monster_surge", _) => format!("{region}의 몬스터 급증이 제풀에 가라앉았다."),
        ("trade_route_closed", _) if success => format!("{region}의 교역로가 다시 열렸다."),
        ("trade_route_closed", _) => format!("{region}의 교역로 폐쇄가 길어진 끝에 풀렸다."),
        ("wounded_traveler", _) if success => format!("{region}에서 발견된 부상자가 구조되었다."),
        ("wounded_traveler", _) => format!("{region}의 부상자는 끝내 도움을 받지 못했다."),
        (other, _) => format!("{region}의 {other} 사건이 끝났다."),
    }
}

/// Chief 의 결정 소식: 누가 누구(어느 지역)에게 무엇을 했는지.
pub(super) fn chief_action(
    names: Names<'_>,
    faction: &FactionId,
    kind: ChiefActionKind,
    target: Option<&FactionId>,
    region: Option<&RegionId>,
) -> String {
    let who = names.faction(faction);
    let other = target.map_or_else(String::new, |id| names.faction(id));
    let place = region.map(|id| names.region(id));
    match (kind, place) {
        (ChiefActionKind::Scout, Some(place)) => {
            format!(
                "{} {} 정찰대를 보냈다.",
                attach(&who, i_ga),
                attach(&place, euro)
            )
        }
        (ChiefActionKind::Scout, None) => {
            format!("{} {other} 쪽으로 정찰대를 보냈다.", attach(&who, i_ga))
        }
        (ChiefActionKind::Attack, Some(place)) => format!(
            "{} {}의 {} 공격했다.",
            attach(&who, i_ga),
            other,
            attach(&place, eul_reul)
        ),
        (ChiefActionKind::Attack, None) => {
            format!(
                "{} {} 공격했다.",
                attach(&who, i_ga),
                attach(&other, eul_reul)
            )
        }
        (ChiefActionKind::Negotiate, _) => format!(
            "{} {} 협상에 나섰다.",
            attach(&who, i_ga),
            attach(&other, wa_gwa)
        ),
        (ChiefActionKind::Supply, _) => format!("{} 보급에 나섰다.", attach(&who, i_ga)),
    }
}

/// 영토 통제권이 넘어갔다는 뉴스.
pub(super) fn territory_changed(
    names: Names<'_>,
    region: &RegionId,
    from: &FactionId,
    to: &FactionId,
) -> String {
    format!(
        "{} 통제권이 {}에서 {} 넘어갔다.",
        names.region(region),
        names.faction(from),
        attach(&names.faction(to), euro)
    )
}

/// 보급 지원(세력의 식량 보급)이 사건을 밀었다는 뉴스.
pub(super) fn supplied(names: Names<'_>, event: &WorldEvent, food: u32) -> String {
    let who = event
        .factions
        .first()
        .map_or_else(String::new, |id| names.faction(id));
    format!(
        "{} 식량 {food}가량을 들여와 {}의 사정이 나아졌다.",
        attach(&who, i_ga),
        names.region(&event.region)
    )
}

/// 운영자가 사건을 거뒀다는 뉴스 (결과 없이 끝난다).
pub(super) fn cancelled(names: Names<'_>, event: &WorldEvent) -> String {
    let title = template(&event.template.0).map_or(event.template.0.as_str(), |t| t.title);
    format!(
        "{}의 {title} 사건이 거두어졌다.",
        names.region(&event.region)
    )
}

/// 플레이어의 기여가 사건을 밀었다는 뉴스: 사건 이름·누적 진행도에 근거한다.
pub(super) fn contributed(
    names: Names<'_>,
    event: &WorldEvent,
    kind: ContributionKind,
    amount: u32,
) -> String {
    let region = names.region(&event.region);
    let title = template(&event.template.0).map_or(event.template.0.as_str(), |t| t.title);
    let percent = (event.progress_ratio() * 100.0) as u32;
    match kind {
        ContributionKind::Supply => {
            format!("{region}에 식량 {amount}가량이 전해져 {title} 해결이 {percent}%에 이르렀다.")
        }
        ContributionKind::Scout => {
            format!(
                "{} 살핀 정찰 보고가 들어와 {title} 해결이 {percent}%에 이르렀다.",
                attach(&region, eul_reul)
            )
        }
        ContributionKind::Hunt => {
            format!("{region}에서 적이 격퇴되어 {title} 해결이 {percent}%에 이르렀다.")
        }
    }
}
