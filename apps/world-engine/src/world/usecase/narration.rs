//! 전투 결과·부대 변경의 서버 템플릿 문장 (AI 서술이 아니다).
//! 전투 요약은 두 줄이다: 한 줄 요약, 그리고 판정 수치 한 줄.

use living_world_protocol::{BattleEndInfo, BattleResult, BattleSide};
use living_world_rules::battle::constants::TICKS_PER_SECOND;

use super::josa::{attach, eul_reul, euro, i_ga, wa_gwa};
use super::outcome::Share;
use super::place;

/// 전투 종료 이벤트 문장. `enemy` 는 조우 상대의 이름, `share` 는 플레이어가 받는 경험치 정산 (D-053·D-093, 승리가 아니면 `None`).
pub(super) fn battle_ended(end: &BattleEndInfo, enemy: &str, share: Option<&Share>) -> String {
    let mut text = format!("{}\n{}", summary(end, enemy, share), numbers(end));
    if let Some(place) = &end.place {
        text.push_str(&format!("\n{}", place::line(place)));
    }
    text
}

fn summary(end: &BattleEndInfo, enemy: &str, share: Option<&Share>) -> String {
    if !end.tamed.is_empty() {
        return format!("{} 길들였다.", attach(enemy, eul_reul));
    }
    match &end.result {
        BattleResult::Victory {
            experience,
            boss_experience,
            gold,
            drops,
        } => {
            if *experience == 0
                && *gold == 0
                && drops.is_empty()
                && share.is_none_or(|share| share.boss.is_none())
            {
                // 상대가 달아났거나 틱 상한에서 살아 있었다: 쓰러뜨린 적이 없으면 보상도 없다.
                format!("{} 물리쳤지만 얻은 것은 없다.", attach(enemy, eul_reul))
            } else {
                let exp = exp_text(*experience - *boss_experience, share);
                format!(
                    "{} 쓰러뜨렸다. {exp}, 골드 +{gold}.",
                    attach(enemy, eul_reul)
                )
            }
        }
        BattleResult::Defeat { .. } => {
            format!("{enemy}에게 쓰러져 성문으로 후송됐다.")
        }
        BattleResult::Fled => format!("{enemy}에게서 달아났다. 얻은 것은 없다."),
        BattleResult::Draw => format!("{} 결판을 내지 못하고 물러섰다.", attach(enemy, wa_gwa)),
    }
}

/// 경험치 문장: 일반 풀은 플레이어 몫과 전체, 보스 방이면 보스 몫을 따로 보인다 (`normal` 은 보스 처치 경험치를 뺀 전체).
fn exp_text(normal: u32, share: Option<&Share>) -> String {
    let normal_part = share.map_or(u64::from(normal), |share| {
        share.player - share.boss.as_ref().map_or(0, |boss| boss.player)
    });
    let boss = share.and_then(|share| share.boss.as_ref());
    let normal_text = if normal_part != u64::from(normal) {
        format!("경험치 +{normal_part} (전체 {normal}, 파티 규모 반영)")
    } else {
        format!("경험치 +{normal_part}")
    };
    let Some(boss) = boss else {
        return normal_text;
    };
    let nth = match boss.kills_before {
        0 => "첫 처치",
        1 => "두 번째 처치",
        _ => "반복 처치",
    };
    let boss_text = format!("보스 경험치 +{} ({nth})", boss.player);
    if normal == 0 {
        boss_text
    } else {
        format!("{normal_text}, {boss_text}")
    }
}

/// 판정 수치 한 줄: 전투 길이, 아군이 준 피해와 받은 피해 합, 결과별 추가 수치.
fn numbers(end: &BattleEndInfo) -> String {
    let allied = end
        .unit_records
        .iter()
        .filter(|record| record.side == BattleSide::Allied);
    let (dealt, taken) = allied.fold((0, 0), |(dealt, taken), record| {
        (dealt + record.damage_dealt, taken + record.damage_taken)
    });
    let base = format!(
        "{} · 준 피해 {dealt} · 받은 피해 {taken}",
        seconds(end.tick)
    );
    match &end.result {
        BattleResult::Defeat {
            hp_recovery_ratio,
            experience_loss_ratio,
            injured_units,
        } => format!(
            "{base} · HP {}% 회복 · 경험치 -{}% · 부상 {}명",
            percent(*hp_recovery_ratio),
            percent(*experience_loss_ratio),
            injured_units.len()
        ),
        _ => base,
    }
}

/// 틱을 초로 환산한다 (소수 첫째 자리 반올림, 예 "7.0초").
fn seconds(tick: u32) -> String {
    format!("{:.1}초", f64::from(tick) / f64::from(TICKS_PER_SECOND))
}

fn percent(ratio: f64) -> u32 {
    (ratio * 100.0).round() as u32
}

/// 편입 문장 (부대 사용 슬롯 수 포함).
pub(super) fn unit_enlisted(name: &str, used: usize, capacity: usize) -> String {
    format!(
        "{} 부대에 합류했다.\n부대 {used}/{capacity}",
        attach(name, i_ga)
    )
}

pub(super) fn tamed_pending(name: &str, held: usize, limit: usize) -> String {
    format!(
        "{} 길들였지만 부대가 가득 차 보류했다.\n보류 {held}/{limit}",
        attach(name, eul_reul)
    )
}

pub(super) fn pending_auto_released(name: &str, limit: usize) -> String {
    format!(
        "보류가 가득 차 {} 자연으로 돌려보냈다.\n보류 상한 {limit}",
        attach(name, eul_reul)
    )
}

pub(super) fn unit_released(name: &str) -> String {
    format!("{} 방생했다.", attach(name, eul_reul))
}

pub(super) fn unit_recruited(name: &str, fee: u32) -> String {
    format!("{} 고용했다. 계약금 {fee} 금화.", attach(name, eul_reul))
}

pub(super) fn unit_promoted(name: &str, from: &str, to: &str) -> String {
    format!(
        "{name}{} {from}에서 {} 승급했다.",
        i_ga(name),
        attach(to, euro)
    )
}

pub(super) fn unit_dismissed(name: &str) -> String {
    format!("{} 내보냈다.", attach(name, eul_reul))
}

pub(super) fn tactic_set(label: &str) -> String {
    format!("부대 전술을 {} 정했다.", attach(label, euro))
}

/// 진형을 저장했다 (`cells` 0 이면 해제).
pub(super) fn formation_set(cells: u32) -> String {
    if cells == 0 {
        "진형을 해제했다. 전투 위치는 자동 배치로 돌아간다.".to_owned()
    } else {
        format!("진형을 정했다. {cells}칸이 전투 시작 위치가 된다.")
    }
}

/// 전리품을 가방에 넣었다.
pub(super) fn item_gained(name: &str, count: u32) -> String {
    format!("{} {count}개를 얻었다.", attach(name, eul_reul))
}

/// 가방이 가득 차 전리품을 보류했다.
pub(super) fn loot_pending(name: &str, count: u32) -> String {
    format!(
        "가방이 가득 차 {} {count}개를 두고 왔다. 칸이 생기면 가져올 수 있다.",
        attach(name, eul_reul)
    )
}

/// 보류가 넘쳐 가장 오래된 전리품을 포기했다.
pub(super) fn loot_discarded(name: &str, count: u32) -> String {
    format!(
        "두고 온 짐이 너무 많아 {} {count}개를 포기했다.",
        attach(name, eul_reul)
    )
}

/// 장비를 착용했다.
pub(super) fn equipped(name: &str) -> String {
    format!("{} 착용했다.", attach(name, eul_reul))
}

/// 장비를 벗었다.
pub(super) fn unequipped(name: &str) -> String {
    format!("{} 벗었다.", attach(name, eul_reul))
}

/// 소모품을 썼다. `effects` 는 "HP +40" 같은 조각.
pub(super) fn item_used(name: &str, effects: &[String]) -> String {
    format!("{} 썼다. {}", attach(name, eul_reul), effects.join(", "))
}

/// 아이템을 버렸다.
pub(super) fn item_discarded(name: &str, count: u32) -> String {
    format!("{} {count}개를 버렸다.", attach(name, eul_reul))
}

/// 보류 전리품을 가져왔다.
pub(super) fn loot_claimed(name: &str, count: u32) -> String {
    format!("두고 온 {} {count}개를 가져왔다.", attach(name, eul_reul))
}

/// 상점에서 샀다.
pub(super) fn item_bought(name: &str, count: u32, gold: u64) -> String {
    format!("{} {count}개를 {gold}골드에 샀다.", attach(name, eul_reul))
}

/// 상점에 팔았다.
pub(super) fn item_sold(name: &str, count: u32, gold: u64) -> String {
    format!(
        "{} {count}개를 팔아 {gold}골드를 받았다.",
        attach(name, eul_reul)
    )
}

/// 재료를 한꺼번에 팔았다.
pub(super) fn materials_sold(gold: u64) -> String {
    format!("재료를 모두 팔아 {gold}골드를 받았다.")
}

#[cfg(test)]
mod tests {
    use living_world_domain::EntityId;
    use living_world_protocol::{BattleId, UnitRecordInfo};

    use super::*;

    fn end(result: BattleResult) -> BattleEndInfo {
        BattleEndInfo {
            battle_id: BattleId(1),
            tick: 35,
            result,
            tamed: Vec::new(),
            unit_records: vec![UnitRecordInfo {
                id: EntityId(1),
                side: BattleSide::Allied,
                damage_dealt: 33,
                damage_taken: 4,
                injured: false,
                withdrawn: false,
                withdrawn_tick: None,
            }],
            place: None,
            replay_available: false,
            party: None,
        }
    }

    #[test]
    fn a_victory_is_a_summary_line_and_a_numbers_line() {
        let victory = BattleResult::Victory {
            experience: 30,
            boss_experience: 0,
            gold: 5,
            drops: Vec::new(),
        };
        assert_eq!(
            battle_ended(&end(victory), "늑대", None),
            "늑대를 쓰러뜨렸다. 경험치 +30, 골드 +5.\n7.0초 · 준 피해 33 · 받은 피해 4"
        );
    }

    #[test]
    fn a_shared_victory_shows_the_players_part_and_the_total() {
        let victory = BattleResult::Victory {
            experience: 210,
            boss_experience: 0,
            gold: 0,
            drops: Vec::new(),
        };
        assert!(
            battle_ended(
                &end(victory),
                "숲멧돼지 6마리",
                Some(&Share {
                    player: 23,
                    monster: 11,
                    boss: None
                })
            )
            .starts_with(
                "숲멧돼지 6마리를 쓰러뜨렸다. 경험치 +23 (전체 210, 파티 규모 반영), 골드 +0."
            )
        );
    }

    #[test]
    fn a_boss_room_victory_shows_the_boss_part_apart_and_counts_it_in_the_total() {
        use crate::world::usecase::outcome::reward::BossShareLine;
        let victory = BattleResult::Victory {
            experience: 120,
            boss_experience: 90,
            gold: 0,
            drops: Vec::new(),
        };
        let share = |kills_before| Share {
            player: 15 + 450,
            monster: 7 + 56,
            boss: Some(BossShareLine {
                player: 450,
                kills_before,
            }),
        };
        let first = battle_ended(&end(victory.clone()), "광산 감독관", Some(&share(0)));
        assert!(
            first.contains("경험치 +15 (전체 30, 파티 규모 반영), 보스 경험치 +450 (첫 처치)"),
            "{first}"
        );
        let again = battle_ended(&end(victory.clone()), "광산 감독관", Some(&share(1)));
        assert!(again.contains("보스 경험치 +450 (두 번째 처치)"), "{again}");
        let later = battle_ended(&end(victory), "광산 감독관", Some(&share(5)));
        assert!(later.contains("보스 경험치 +450 (반복 처치)"), "{later}");
    }

    #[test]
    fn a_victory_without_bounty_says_nothing_was_gained() {
        let empty = BattleResult::Victory {
            experience: 0,
            boss_experience: 0,
            gold: 0,
            drops: Vec::new(),
        };
        assert!(battle_ended(&end(empty), "늑대", None).contains("얻은 것은 없다"));
    }

    #[test]
    fn a_defeat_names_the_penalty_numbers() {
        let defeat = BattleResult::Defeat {
            hp_recovery_ratio: 0.3,
            experience_loss_ratio: 0.1,
            injured_units: vec![EntityId(5)],
        };
        let text = battle_ended(&end(defeat), "오크", None);
        assert!(text.contains("후송"));
        assert!(
            text.ends_with("HP 30% 회복 · 경험치 -10% · 부상 1명"),
            "{text}"
        );
    }
}
