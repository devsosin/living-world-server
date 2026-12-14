//! 세력 틱 고정 값. 수치는 모두 가설이다 (open-questions: SRV-39).

use living_world_domain::EntityId;

/// 세력 틱 주기 (게임 시간, design/07 Chief 주기).
pub const TICK_HOURS: u64 = 6;

/// 병력 1 명이 틱마다 먹는 식량 = 병력 ÷ `FOOD_UPKEEP_DIVISOR`.
pub const FOOD_UPKEEP_DIVISOR: u32 = 10;
/// 영토 하나가 틱마다 내는 식량: 기본 + 안정도 ÷ `PRODUCTION_STABILITY_DIVISOR`.
pub const PRODUCTION_BASE: u32 = 10;
pub const PRODUCTION_STABILITY_DIVISOR: u32 = 5;
/// 식량 보유 상한 = 병력 상한 × 이 배수 (곳간이 끝없이 차지 않게 한다).
pub const FOOD_STOCK_PER_TROOP_CAP: u32 = 3;
/// 영토 안정도가 틱마다 되돌아오는 양 (사건 피해로 바닥에 붙지 않게 한다).
pub const STABILITY_RECOVERY: i32 = 1;
/// 세력이 스스로 식량을 보급해도 사건 진행도에 들어가는 비율(%): 사건은 플레이어 개입이 있어야 풀린다.
pub const CHIEF_ASSIST_PERCENT: u32 = 25;

/// 식량이 바닥나면 틱마다 병력의 이 퍼센트가 이탈한다.
pub const STARVATION_DESERT_PERCENT: u32 = 5;

/// 지역 위험도 한 단계가 Chief 위험 입력(0~100)에 더하는 값, 사건 위험 가산 한 단계의 값.
pub const RISK_PER_DANGER: u8 = 20;
pub const RISK_PER_EVENT_BONUS: u8 = 10;

/// 적대 사건이 막히지 못했을 때 그 지역이 입는 피해.
pub const SETBACK_STABILITY_LOSS: i32 = 10;
pub const SETBACK_GARRISON_LOSS: u32 = 10;

/// 국경전 결과가 양측 병력에서 덜어 내는 비율(%) — `rules::war` 단계전(SRV-41)이 들어오기 전의 단순 손실.
pub const CONFLICT_LOSS_PERCENT: u32 = 10;
/// 방어 성공 때 안정도 상승, 점령 직후의 안정도와 점령군이 남기는 주둔 비율(병력의 %).
pub const DEFENSE_STABILITY_GAIN: i32 = 10;
pub const OCCUPIED_STABILITY: u8 = 30;
pub const OCCUPIER_GARRISON_PERCENT: u32 = 10;

/// 끝난 사건을 이만큼까지 기억한다 (쿨다운 판정·스냅샷 "최근 끝난 사건").
pub const FINISHED_EVENT_KEEP: usize = 10;

/// 세력 자신이 하는 기여(Chief 보급)를 가리키는 기여자.
pub const NPC_CONTRIBUTOR: EntityId = EntityId(0);

/// 세력 난수의 시드 섞기 값 (조우 난수와 갈라 두어 플레이어 행동이 세력 결정에 끼어들지 않는다).
pub const POLITICS_SEED_MIX: u64 = 0x0F4C_71C5_0000_0001;

/// 보급 기여의 기본 양과 한 번에 낼 수 있는 상한 (식량).
pub const DEFAULT_SUPPLY_AMOUNT: u32 = 10;
pub const MAX_SUPPLY_AMOUNT: u32 = 100;
