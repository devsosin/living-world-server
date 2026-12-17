//! 용병 직업: 고용 전 표시·고용·승급 `promote_unit` (design/33 "용병·사병의 직업", SRV-368).

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::character::exp_for_level;
use living_world_domain::ids::LocationId;
use living_world_domain::unit::{MercenaryPreset, Tavern, Unit, UnitRarity};
use living_world_protocol::{
    ActionId, ActionRequest, ErrorCode, EventBody, EventSeq, PromoteBlock, RecruitBlock,
    TavernView, UnitView,
};
use living_world_rules::growth::grant_xp;
use living_world_rules::random::SeededRandom;

use super::fixture::{Fixture, fixture, request};
use crate::world::errors::WorldError;
use crate::world::usecase::snapshot;

fn preset(id: &str, job: Option<&str>) -> MercenaryPreset {
    MercenaryPreset {
        id: id.into(),
        name: "방패병".into(),
        stats: Attributes {
            max_hp: 80,
            max_mp: 0,
            attack: 6,
            defense: 8,
            accuracy: 4,
            evasion: 2,
        },
        wage: 8,
        signing_fee: 60,
        required_level: 1,
        job: job.map(str::to_owned),
        rolled_job: false,
    }
}

/// 성문 주점(후보: 방패 라인 방패병, 직업 없는 옛 후보)과 넉넉한 금화.
async fn world() -> Fixture {
    let fx = fixture();
    fx.store
        .run(|state| {
            state.catalog.taverns = vec![Tavern {
                id: "gate_tavern".into(),
                location: LocationId::new("gate"),
                candidates: vec![
                    preset("shield_soldier", Some("shield_1")),
                    preset("old_raider", None),
                ],
            }];
            state.character.gold = 100_000;
        })
        .await
        .unwrap();
    fx
}

async fn act(fx: &Fixture, mut req: ActionRequest) -> Result<(), WorldError> {
    req.expected_state_version = fx.version().await;
    fx.act(req).await
}

fn code(result: Result<(), WorldError>) -> ErrorCode {
    match result {
        Err(WorldError::Rejected(error)) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

fn promote(unit: u64, key: &str) -> ActionRequest {
    request(ActionId::PromoteUnit, Some(&unit.to_string()), 0, key)
}

async fn hire(fx: &Fixture, id: &str, key: &str) -> Unit {
    act(fx, request(ActionId::RecruitMercenary, Some(id), 0, key))
        .await
        .unwrap();
    fx.store
        .run(|state| state.army.units().last().cloned().unwrap())
        .await
        .unwrap()
}

/// 용병 레벨을 `level` 로 올린다 (플레이어 레벨 상한을 같이 올린다).
async fn level_to(fx: &Fixture, id: u64, level: u32) {
    fx.store
        .run(move |state| {
            state.character.level = state.character.level.max(level);
            let unit = state.army.get_mut(EntityId(id)).unwrap();
            grant_xp(unit, None, &[], exp_for_level(level), level);
        })
        .await
        .unwrap();
}

async fn set_gold(fx: &Fixture, gold: u32) {
    fx.store
        .run(move |state| state.character.gold = gold)
        .await
        .unwrap();
}

async fn gold(fx: &Fixture) -> u32 {
    fx.store.run(|state| state.character.gold).await.unwrap()
}

async fn events(fx: &Fixture) -> Vec<EventBody> {
    fx.store
        .run(|state| state.events.since(EventSeq(0)))
        .await
        .unwrap()
        .into_iter()
        .map(|event| event.body)
        .collect()
}

async fn view_of(fx: &Fixture, id: u64) -> UnitView {
    snapshot(&fx.store, fx.clock.clone())
        .await
        .unwrap()
        .army
        .units
        .into_iter()
        .find(|unit| unit.unit.id == EntityId(id))
        .unwrap()
}

async fn tavern_view(fx: &Fixture) -> TavernView {
    snapshot(&fx.store, fx.clock.clone())
        .await
        .unwrap()
        .tavern
        .unwrap()
}

async fn can_promote_listed(fx: &Fixture) -> bool {
    snapshot(&fx.store, fx.clock.clone())
        .await
        .unwrap()
        .available_actions
        .contains(&ActionId::PromoteUnit)
}

#[tokio::test]
async fn the_tavern_hides_rarity_and_job_shows_a_flat_fee_and_the_odds_table() {
    let fx = world().await;
    fx.next_hire_is(UnitRarity::Epic).await;
    let view = tavern_view(&fx).await;
    // 후보 JSON 에는 희귀도·직업·기본 스탯이 없고, 계약금·일급은 희귀도와 무관한 프리셋 값이다.
    for candidate in &view.candidates {
        let json = serde_json::to_value(candidate).unwrap();
        for key in [
            "rarity",
            "job",
            "base_stats",
            "initial_stats",
            "base_signing_fee",
            "base_wage",
        ] {
            assert!(json.get(key).is_none(), "{key}");
        }
    }
    assert_eq!(
        (view.candidates[0].signing_fee, view.candidates[0].wage),
        (60, 8)
    );
    // 전체 확률표는 천장 없이 75/20/4.5/0.5% 이고 합이 1000 이다.
    let odds: Vec<(UnitRarity, u32)> = view
        .rarity_odds
        .iter()
        .map(|odds| (odds.rarity, odds.permille))
        .collect();
    assert_eq!(
        odds,
        [
            (UnitRarity::Common, 750),
            (UnitRarity::Rare, 200),
            (UnitRarity::Epic, 45),
            (UnitRarity::Legendary, 5)
        ]
    );

    // 고용 결과: 굴린 희귀도·직업이 이벤트와 유닛에 나오고, 계약금은 고정, 일급에만 배율이 곱해진다.
    let unit = hire(&fx, "shield_soldier", "h").await;
    assert_eq!(unit.sheet.rarity, Some(UnitRarity::Epic));
    assert_eq!(unit.sheet.job.as_deref(), Some("shield_1"));
    assert_eq!(unit.upkeep.wage, Some(20));
    assert_eq!(gold(&fx).await, 100_000 - 60);
    let EventBody::UnitRecruited { unit: shown, .. } = events(&fx)
        .await
        .into_iter()
        .rev()
        .find(|event| matches!(event, EventBody::UnitRecruited { .. }))
        .unwrap()
    else {
        unreachable!()
    };
    assert_eq!(shown.unit.sheet.rarity, Some(UnitRarity::Epic));
    assert_eq!(shown.job.unwrap().job.id, "shield_1");
    let job = view_of(&fx, unit.id.0).await.job.unwrap();
    assert_eq!((job.job.id.as_str(), job.max_tier), ("shield_1", 3));
}

#[tokio::test]
async fn rolled_job_candidates_get_a_seeded_job_and_the_same_world_rolls_the_same() {
    let hire_two = || async {
        let fx = world().await;
        fx.store
            .run(|state| {
                state.catalog.taverns[0].candidates[0].rolled_job = true;
                state.catalog.taverns[0].candidates[0].job = None;
                state.rng = SeededRandom::new(77);
            })
            .await
            .unwrap();
        let a = hire(&fx, "shield_soldier", "a").await;
        let b = hire(&fx, "shield_soldier", "b").await;
        [a, b].map(|unit| (unit.sheet.rarity, unit.sheet.job.clone(), unit.name.clone()))
    };
    let first = hire_two().await;
    assert_eq!(first, hire_two().await, "같은 월드 난수면 같은 결과");
    for (rarity, job, name) in &first {
        assert!(rarity.is_some());
        let job = job.as_deref().unwrap();
        assert!(job.ends_with("_1"), "{job}");
        assert!(!name.is_empty() && name != "방패병" || job == "shield_1");
    }
}

#[tokio::test]
async fn blocked_and_the_recruit_result_agree_on_the_flat_fee_whatever_the_rarity() {
    let fx = world().await;
    fx.next_hire_is(UnitRarity::Legendary).await;
    // 계약금은 희귀도와 무관하게 60: 59 로는 막히고 60 이면 된다.
    set_gold(&fx, 59).await;
    let view = tavern_view(&fx).await;
    assert_eq!(view.candidates[0].signing_fee, 60);
    assert_eq!(
        view.candidates[0].blocked,
        Some(RecruitBlock::NotEnoughGold)
    );
    assert_eq!(
        code(
            act(
                &fx,
                request(ActionId::RecruitMercenary, Some("shield_soldier"), 0, "r1")
            )
            .await
        ),
        ErrorCode::NotEnoughGold
    );
    // 거절은 난수를 쓰지 않는다: 같은 희귀도(전설)가 그대로 나온다.
    set_gold(&fx, 60).await;
    assert_eq!(tavern_view(&fx).await.candidates[0].blocked, None);
    let unit = hire(&fx, "shield_soldier", "r2").await;
    assert_eq!(unit.sheet.rarity, Some(UnitRarity::Legendary));
    assert_eq!(gold(&fx).await, 0);
}

#[tokio::test]
async fn promoting_spends_scaled_gold_changes_the_job_and_emits_the_event() {
    let fx = world().await;
    fx.next_hire_is(UnitRarity::Rare).await;
    let unit = hire(&fx, "shield_soldier", "h").await;
    level_to(&fx, unit.id.0, 100).await;
    let before = view_of(&fx, unit.id.0).await;
    let next = before.job.as_ref().unwrap().next.clone().unwrap();
    assert_eq!(
        (next.job_id.as_str(), next.min_level, next.cost),
        ("shield_2", 100, 960)
    );
    assert!(next.can_promote && next.blocked_reason.is_none());
    assert!(can_promote_listed(&fx).await);

    let gold_before = gold(&fx).await;
    act(&fx, promote(unit.id.0, "p1")).await.unwrap();
    assert_eq!(gold(&fx).await, gold_before - 960);
    let after = view_of(&fx, unit.id.0).await;
    assert_eq!(after.unit.sheet.job.as_deref(), Some("shield_2"));
    let job = after.job.unwrap();
    assert_eq!((job.job.tier, job.job.name.as_str()), (2, "중장병"));
    assert_eq!(job.next.unwrap().min_level, 400);
    assert!(after.unit.stats.max_hp > before.unit.stats.max_hp);
    assert_eq!(after.unit.growth.level, before.unit.growth.level);
    let EventBody::UnitPromoted {
        unit_id,
        from_job,
        to_job,
        gold_spent,
        changes,
    } = events(&fx).await.into_iter().last().unwrap()
    else {
        panic!("unit_promoted 이벤트여야 한다");
    };
    assert_eq!(
        (unit_id, from_job.as_str(), to_job.as_str(), gold_spent),
        (unit.id, "shield_1", "shield_2", 960)
    );
    assert!(!changes.is_empty());
    // 레벨 400 이 아직 아니라 다시 승급은 못 한다 (LEVEL_TOO_LOW).
    assert_eq!(
        code(act(&fx, promote(unit.id.0, "p2")).await),
        ErrorCode::LevelTooLow
    );
    assert!(!can_promote_listed(&fx).await);
}

#[tokio::test]
async fn the_same_request_twice_pays_once() {
    let fx = world().await;
    let unit = hire(&fx, "shield_soldier", "h").await;
    level_to(&fx, unit.id.0, 100).await;
    let mut req = promote(unit.id.0, "same");
    req.expected_state_version = fx.version().await;
    let gold_before = gold(&fx).await;
    let a = fx.act(req.clone()).await;
    let b = fx.act(req).await;
    assert!(a.is_ok() && b.is_ok());
    assert_eq!(
        gold_before - gold(&fx).await,
        unit.sheet.rarity_or_default().scale_price(600)
    );
    assert_eq!(
        events(&fx)
            .await
            .iter()
            .filter(|event| matches!(event, EventBody::UnitPromoted { .. }))
            .count(),
        1
    );
}

#[tokio::test]
async fn rejections_use_the_contract_codes_and_change_nothing() {
    let fx = world().await;
    fx.next_hire_is(UnitRarity::Common).await;
    let unit = hire(&fx, "shield_soldier", "h").await;
    let legacy = hire(&fx, "old_raider", "h2").await;
    let version = fx.version().await;
    // 레벨 99.
    level_to(&fx, unit.id.0, 99).await;
    let before = view_of(&fx, unit.id.0).await;
    assert_eq!(
        before
            .job
            .as_ref()
            .unwrap()
            .next
            .as_ref()
            .unwrap()
            .blocked_reason,
        Some(PromoteBlock::LevelTooLow)
    );
    assert_eq!(
        code(act(&fx, promote(unit.id.0, "a")).await),
        ErrorCode::LevelTooLow
    );
    // 모르는 유닛·직업 없는 유닛.
    assert_eq!(
        code(act(&fx, promote(9_999, "b")).await),
        ErrorCode::TargetNotFound
    );
    assert_eq!(
        code(act(&fx, promote(legacy.id.0, "c")).await),
        ErrorCode::InvalidAction
    );
    // 골드 부족.
    level_to(&fx, unit.id.0, 100).await;
    set_gold(&fx, 599).await;
    assert_eq!(
        code(act(&fx, promote(unit.id.0, "d")).await),
        ErrorCode::NotEnoughGold
    );
    let blocked = view_of(&fx, unit.id.0).await.job.unwrap().next.unwrap();
    assert_eq!(blocked.blocked_reason, Some(PromoteBlock::NotEnoughGold));
    assert!(!can_promote_listed(&fx).await);
    assert_eq!(gold(&fx).await, 599);
    assert_eq!(
        view_of(&fx, unit.id.0).await.unit.sheet.job.as_deref(),
        Some("shield_1")
    );
    assert!(fx.version().await >= version);
}

#[tokio::test]
async fn a_common_unit_stops_at_tier_2_and_a_rare_one_reaches_tier_3() {
    let fx = world().await;
    for (rarity, tiers) in [(UnitRarity::Common, 2), (UnitRarity::Rare, 3)] {
        fx.next_hire_is(rarity).await;
        let unit = hire(&fx, "shield_soldier", &format!("h{tiers}")).await;
        level_to(&fx, unit.id.0, 400).await;
        set_gold(&fx, 1_000_000).await;
        act(&fx, promote(unit.id.0, &format!("p{tiers}a")))
            .await
            .unwrap();
        let second = act(&fx, promote(unit.id.0, &format!("p{tiers}b"))).await;
        let view = view_of(&fx, unit.id.0).await.job.unwrap();
        if tiers == 2 {
            assert_eq!(code(second), ErrorCode::InvalidAction);
            assert_eq!((view.job.tier, view.max_tier), (2, 2));
            assert!(view.next.is_none());
        } else {
            second.unwrap();
            let view = view_of(&fx, unit.id.0).await.job.unwrap();
            assert_eq!((view.job.id.as_str(), view.max_tier), ("shield_3", 3));
            assert!(view.next.is_none());
            assert_eq!(
                code(act(&fx, promote(unit.id.0, "p3c")).await),
                ErrorCode::InvalidAction
            );
        }
    }
}

#[tokio::test]
async fn promotion_is_refused_in_battle() {
    let fx = world().await;
    let unit = hire(&fx, "shield_soldier", "h").await;
    level_to(&fx, unit.id.0, 100).await;
    fx.store.run(|state| state.engaging = true).await.unwrap();
    assert_eq!(
        code(act(&fx, promote(unit.id.0, "b1")).await),
        ErrorCode::InBattle
    );
}

#[tokio::test]
async fn jobless_units_keep_their_old_json() {
    let fx = world().await;
    let legacy = hire(&fx, "old_raider", "h").await;
    let json = serde_json::to_value(view_of(&fx, legacy.id.0).await).unwrap();
    for key in ["job", "job_id", "rarity"] {
        assert!(json.get(key).is_none(), "{key}");
    }
}
