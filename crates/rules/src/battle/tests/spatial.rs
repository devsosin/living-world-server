//! 공간 색인: 큰 전투에서 색인 탐색이 전체 훑기와 같은 표적을 고르고 (탐색마다 대조한다, `policy::target`),
//! 결과가 같은 시드에서 늘 같다. 지문은 색인을 넣기 전(RULE_VERSION 14)의 전투와 같아야 한다.

use living_world_domain::EntityId;
use living_world_domain::unit::Tactic;

use super::fixtures::{participant, run, stats};
use crate::battle::constants::{LEGACY_RULE_VERSION, RULE_VERSION};
use crate::battle::*;

/// 아군 `allied` 명(첫 명이 플레이어)과 적 `hostile` 명. 전술·스킬을 ID 로 섞는다.
fn setup(allied: u64, hostile: u64, seed: u64) -> BattleSetup {
    let mut participants = Vec::new();
    for i in 0..allied + hostile {
        let side = if i < allied {
            Side::Allied
        } else {
            Side::Hostile
        };
        let id = if i < allied { 1 + i } else { 1000 + i };
        let roll = id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56;
        let hp = if i == 0 {
            100_000
        } else {
            40 + (roll % 40) as u32
        };
        let mut unit = participant(id, side, i == 0, stats(hp, 8 + (roll % 5) as u32, 6));
        unit.tactic = match roll % 3 {
            0 => Tactic::Attack,
            1 => Tactic::Balanced,
            _ => Tactic::Retreat,
        };
        participants.push(unit);
    }
    let mut setup = BattleSetup::new(BattleId(7), seed, participants);
    for i in 0..hostile {
        let id = EntityId(1000 + allied + i);
        match i % 4 {
            0 => setup
                .unit_skills
                .push((id, vec![Ability::PowerStrike, Ability::Guard])),
            1 => setup.unit_skills.push((id, vec![Ability::AimedShot])),
            _ => {}
        }
    }
    for i in 1..allied {
        match i % 3 {
            0 => setup
                .unit_skills
                .push((EntityId(1 + i), vec![Ability::Charge])),
            1 => setup
                .unit_skills
                .push((EntityId(1 + i), vec![Ability::PackHunt])),
            _ => {}
        }
    }
    setup.config.max_ticks = 200;
    setup
}

/// 틱마다 위치·HP·이벤트 수를 접은 지문.
fn fingerprint(ticks: &[TickResult]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut mix = |value: u64| hash = (hash ^ value).wrapping_mul(0x0100_0000_01b3);
    for tick in ticks {
        mix(tick.events.len() as u64);
        for unit in &tick.units {
            mix(u64::from(unit.hp));
            mix(unit.position.x.to_bits());
            mix(unit.position.y.to_bits());
        }
    }
    hash
}

#[test]
fn indexed_search_matches_full_scan_in_a_crowded_battle() {
    // 기본 배치는 좁은 맵 밖으로 줄지어 서므로 맵 밖 좌표와 한쪽으로 쏠린 칸도 지난다.
    let (state, ticks) = run(setup(60, 80, 3));
    assert!(state.is_finished());
    assert!(ticks.iter().any(|t| !t.events.is_empty()));
}

#[test]
fn same_seed_gives_same_battle() {
    let a = fingerprint(&run(setup(40, 50, 11)).1);
    let b = fingerprint(&run(setup(40, 50, 11)).1);
    assert_eq!(a, b);
}

/// 색인을 넣기 전 코드(RULE_VERSION 14)로 구한 지문. 12v20 은 그대로이고, 60v80·200v200 은 RULE_VERSION 16(도주 구역 폭 1.5)에서 다시 구했다.
/// 규칙 버전 16 설정은 옛 명중·피해 식으로 같은 지문을 낸다(옛 기록 다시 보기). 결과가 바뀌면 규칙 버전을 올려야 한다.
#[test]
fn battles_of_rule_version_16_keep_their_fingerprints() {
    let golden = [
        (12, 20, 1, 16_347_608_648_412_608_401_u64),
        (60, 80, 3, 12_692_112_902_887_671_112),
        (200, 200, 5, 8_028_642_478_110_380_661),
    ];
    for (allied, hostile, seed, expected) in golden {
        let mut battle = setup(allied, hostile, seed);
        battle.config.rule_version = LEGACY_RULE_VERSION;
        let ticks = run(battle).1;
        assert_eq!(fingerprint(&ticks), expected, "v16 {allied}v{hostile}");
    }
}

/// 규칙 버전 17(명중 비율식·피해 하한)의 지문. 같은 설정이 늘 같은 전투를 낸다.
#[test]
fn battles_of_rule_version_17_have_their_own_fingerprints() {
    let golden = [
        (12, 20, 1, 11_872_217_129_919_350_338_u64),
        (60, 80, 3, 1_137_729_581_536_909_798),
        (200, 200, 5, 10_312_899_021_324_879_279),
    ];
    for (allied, hostile, seed, expected) in golden {
        let battle = setup(allied, hostile, seed);
        assert_eq!(battle.config.rule_version, RULE_VERSION);
        let ticks = run(battle).1;
        assert_eq!(fingerprint(&ticks), expected, "v17 {allied}v{hostile}");
    }
}
