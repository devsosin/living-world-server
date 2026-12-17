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
use living_world_rules::army::recruit_rarity;
use living_world_rules::growth::grant_xp;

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

/// 다음에 붙을 유닛 ID 를 바꿔 `shield_soldier`(칸 0)의 희귀도가 `rarity` 가 되게 한다 (결정론).
async fn next_hire_is(fx: &Fixture, rarity: UnitRarity) {
    fx.store
        .run(move |state| {
            let seed = state.world_seed;
            let id = (state.last_entity + 1..)
                .find(|id| recruit_rarity(seed, *id, "shield_soldier", 0) == rarity)
                .unwrap();
            state.last_entity = id - 1;
        })
        .await
        .unwrap();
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
async fn the_tavern_shows_rarity_job_scaled_prices_and_the_start_stats_before_hiring() {
    let fx = world().await;
    next_hire_is(&fx, UnitRarity::Epic).await;
    let view = tavern_view(&fx).await;
    let shown = &view.candidates[0];
    assert_eq!(shown.rarity, Some(UnitRarity::Epic));
    let job = shown.job.as_ref().unwrap();
    assert_eq!(
        (job.id.as_str(), job.tier, job.name.as_str()),
        ("shield_1", 1, "방패병")
    );
    assert_eq!((shown.signing_fee, shown.wage), (150, 20));
    assert_eq!(
        (shown.base_signing_fee, shown.base_wage),
        (Some(60), Some(8))
    );
    assert_eq!(shown.initial_stats.unwrap().max_hp, 20 + 6 * 11);
    assert_eq!(shown.base_stats.unwrap().vitality, 11);
    // 직업 없는 옛 후보는 새 필드 없이 옛 값 그대로다.
    let legacy = serde_json::to_value(&view.candidates[1]).unwrap();
    for key in ["rarity", "job", "base_signing_fee", "initial_stats"] {
        assert!(legacy.get(key).is_none(), "{key}");
    }
    assert_eq!(legacy["signing_fee"], 60);

    // 고용 결과가 표시와 같다.
    let unit = hire(&fx, "shield_soldier", "h").await;
    assert_eq!(unit.sheet.rarity, shown.rarity);
    assert_eq!(unit.sheet.job.as_deref(), Some("shield_1"));
    assert_eq!(unit.upkeep.wage, Some(shown.wage));
    assert_eq!(unit.stats, shown.initial_stats.unwrap());
    assert_eq!(gold(&fx).await, 100_000 - shown.signing_fee);
    let job = view_of(&fx, unit.id.0).await.job.unwrap();
    assert_eq!((job.job.id.as_str(), job.max_tier), ("shield_1", 3));
}

#[tokio::test]
async fn blocked_and_the_recruit_result_agree_on_the_scaled_fee() {
    let fx = world().await;
    next_hire_is(&fx, UnitRarity::Legendary).await;
    // 계약금 ×4 = 240: 239 로는 막히고 240 이면 된다 (배율 전 60 으로 보면 어긋난다).
    set_gold(&fx, 239).await;
    let view = tavern_view(&fx).await;
    assert_eq!(view.candidates[0].signing_fee, 240);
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
    set_gold(&fx, 240).await;
    assert_eq!(tavern_view(&fx).await.candidates[0].blocked, None);
    hire(&fx, "shield_soldier", "r2").await;
    assert_eq!(gold(&fx).await, 0);
}

#[tokio::test]
async fn promoting_spends_scaled_gold_changes_the_job_and_emits_the_event() {
    let fx = world().await;
    next_hire_is(&fx, UnitRarity::Rare).await;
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
    next_hire_is(&fx, UnitRarity::Common).await;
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
        next_hire_is(&fx, rarity).await;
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
