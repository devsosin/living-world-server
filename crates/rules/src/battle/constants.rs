//! 전투 수치. 모두 밸런스 가설이다 (design/05 "PHASE 0 가설 값", open-questions 56번).

/// 전투 규칙 버전. 결과가 달라지는 규칙·수치를 바꾸면 올린다 (재현 기록에 함께 남긴다).
/// 28: 플레이어의 피해 스킬이 장착 무기와 무관하게 스킬 자신의 계열 공격 식을 쓴다 (`scales_as`: 화염구=지팡이·조준 사격=활·강타=검, design/33) — 엔진이 계열별 공격값을 `AbilityGrant::attack` 으로 싣는다(장착 무기 계열과 같으면 싣지 않는다). 무기 기술(`scales_as` 가 지팡이가 아닌 계열: 강타=검·조준 사격=활)은 그 계열 무기를 들고 있을 때만 쓴다(`AbilityGrant::requires_weapon`, `WeaponRequired`). 주문(화염구)은 어떤 무기로도 쓰되 지팡이가 아니면 그 무기의 가산·숙련·단련 없이 지능 식만 쓴다 (#387). 활 숙련(단련)의 조준 사격 사거리 보정 `AbilityGrant::range_quarters`(1/4 칸)도 이 버전부터 읽는다 (#403). 27 이하 기록은 두 입력을 무시한다 (`SKILL_FAMILY_RULE_VERSION`).
/// 27: 부대 유닛(용병·사병·포획 몬스터)의 아군 도주 보정에 통솔 효과가 들어간다 — 유닛 종류별 `1.3 − k × λs` (용병·사병 k 0.6, 포획 몬스터 k 0.8, 입력 `unit_leadership_flee`). 통솔이 0 인 부대는 보정이 1.3 이다 (이전 1.0). 전투력(능력치)·사기·유대감 효과는 전투 밖에서 입력 능력치로 들어가므로 이 버전이 읽지 않는다. 26 이하 기록은 입력을 무시한다 (`LEADERSHIP_RULE_VERSION`, D-162, #443).
/// 26: 틱 안 유닛 행동 순서가 목록 순서가 아니라 민첩(이동 속도 능력치) 순이고, 동률은 `(전투 시드, 틱, 유닛 id)` 해시로 틱마다 결정적으로 깬다 — 같은 능력치 대결에서 목록 앞 유닛이 먼저 쳐 승률이 쏠리던 것을 없앤다 (D-166 D, 소유자 2026-12-18, #472). 난수 흐름은 그대로다. 25 이하 기록은 옛 목록 순서로 재생한다 (`INITIATIVE_RULE_VERSION`).
/// 25: 직접 이동 중인 유닛이 공격 대기 중이고 대상이 사거리 안이면 대상에게 더 다가가는 걸음을 멈춘다 (멀어지는 걸음은 허용). 24 이하 기록은 옛 동작(대기 중에도 목표까지 걸음)으로 재생한다 (`DIRECT_HOLD_RULE_VERSION`, #461).
/// 24: 일반 공격 사거리가 유닛마다 다르다 — 무기 계열(검·단검 1.5, 지팡이 3.0, 활 5.0, 아이템 `attack_range` 가 우선)·부대 직업 라인(척후 5.0, 마법 3.0, 그 밖 1.5)·몬스터 1.5. 사거리가 긴 유닛은 사거리까지만 다가가고, 근접 적이 붙으면 공격 대기 중에만 한 걸음씩 물러난다 (D-901~D-903, #450). 23 이하 기록은 모두 근접 사거리로 재생한다 (`RANGE_RULE_VERSION`).
/// 23: 아군 비플레이어 유닛(용병·병사 라인 유닛)이 카탈로그 스킬(마법 `fireball`·검 `power_strike`·척후 `aimed_shot`·방패 `guard`)을 전투 중 쓴다 — 유닛별 순서 목록에서 틱마다 처음 쓸 수 있는 스킬(MP·재사용 대기·적 스킬과 같은 조건)을 쓰고 없으면 일반 공격, MP 는 스킬 비용만큼 줄어든다 (D-159 A, 소유자 2026-12-17). 22 이하 기록은 아군 스킬 입력을 무시한다 (`ALLY_SKILL_RULE_VERSION`). 22 는 아군 도주(SRV-428)다: 병합 순서가 최종 번호를 정한다.
/// 22: 아군 비플레이어 유닛(용병·병사·포획 몬스터)도 적과 같은 겁 곱 도주 식을 쓴다 — 시작 임계는 정책 `retreat_below` 그대로, 틱당 확률 `0.06 × 압력 × (timidity ÷ 50) × 부대 사기 보정 × 통솔 보정`(상한 0.09). 부대 사기 보정 `clamp(1 + (60 − 평균) ÷ 100, 0.7, 1.4)`, 통솔 보정은 결정(D-157) 전까지 1.0 (D-158 A, 소유자 2026-12-17). 21 이하 기록은 옛 아군 도주 식(상한 0.4)으로 재생한다 (`ALLY_FLEE_RULE_VERSION`). 21 은 다른 작업(숨은 단련치)이 쓴다: 이 브랜치에서 21 은 20 과 같게 동작하고 병합 순서가 최종 번호를 정한다.
/// 21: 단계 한정 수련의 숨은 단련치(`hidden_str` 등)를 기본 스탯에 합산한다 (design/35, D-154 A, 1점 = 스탯 0.25 — `HIDDEN_POINTS_PER_STAT`). 전투 규칙 자체는 20 과 같고 입력 능력치만 달라지므로 20 이하 기록도 기록된 입력 그대로 같은 결과로 재생한다 (분기 없음).
/// 20: 적 도주를 종별 겁(`timidity`)·태도로 가른다 — 임계 적대 15%·자극받은 중립 35%, 틱당 확률 `0.06 × 압력 × (timidity ÷ 50)`(상한 0.06), 포획 성공률에 `(50 − timidity) × 0.002`(±0.10) 보정 (D-142·D-143, 소유자 2026-12-17). 후퇴 속도의 이동 능력치 곱은 그대로(D-148). 19 이하 기록은 옛 도주·포획 식으로 재생한다 (`TIMIDITY_RULE_VERSION`).
/// 19: 부대 유닛(용병·병사·포획 몬스터, 스탯 시트가 있는 것)에도 능력치 전투 입력을 싣는다(D-138 식·상한 그대로, 소유자 2026-12-17). 18 이하 기록은 유닛의 입력을 무시해 0/100/100 으로 재생한다 (`UNIT_STAT_INPUT_RULE_VERSION`).
/// 18: 능력치 전투 입력(`UnitCombat`): 치명타 확률(민첩, 상한 45%)·일반 공격 속도(민첩·무기 숙련, 상한 125%)·전투 이동 속도(`unit_speeds`, 민첩, 상한 125%). 17 이하 기록은 `UnitCombat` 을 무시한다 (`STAT_INPUT_RULE_VERSION`).
/// 17: 스탯 체계(design/33): 명중 확률이 비율식(`HIT_CHANCE_SPREAD`·`HIT_CHANCE_SOFTENER`), 피해 하한이 공격(스킬은 위력 반영 값)의 `DAMAGE_FLOOR_PERCENT`%(D-138).
///     16 이하 기록은 옛 식(명중 1점당 1%p·최소 피해 1)으로 다시 돌린다 (`BattleConfig::rule_version`).
/// 16: 도주 구역 폭 3.0 → 1.5 (가장자리에 닿아야 이탈, 진형 허용 칸은 `FORMATION_EDGE_MARGIN` 으로 그대로).
/// 15: 보스 경험치 풀 분리(`Bounty::boss`, `BattleReward::boss_experience`, D-093).
pub const RULE_VERSION: u32 = 28;

/// 옛 식(명중 점수 차 선형·최소 피해 1)을 쓰는 마지막 규칙 버전. 이 버전 이하의 기록은 옛 식으로 재생한다.
/// 설정에 `rule_version` 이 없는 옛 기록도 이 값으로 읽는다.
pub const LEGACY_RULE_VERSION: u32 = 16;

/// 다시 돌릴 수 있는 규칙 버전 (15 이하는 도주 구역 폭 등이 달라 재생을 지원하지 않는다).
pub const REPLAYABLE_RULE_VERSIONS: [u32; 13] =
    [16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28];

/// 능력치 전투 입력(`UnitCombat`: 치명타·공격 속도)을 읽는 첫 규칙 버전. 이보다 낮은 기록은 입력이 있어도 무시해 옛 결과 그대로 재생한다.
pub const STAT_INPUT_RULE_VERSION: u32 = 18;

/// 부대 유닛(플레이어가 아닌 아군)의 능력치 전투 입력을 읽는 첫 규칙 버전. 이보다 낮은 기록은 유닛 입력을 무시해 0/100/100 으로 재생한다.
pub const UNIT_STAT_INPUT_RULE_VERSION: u32 = 19;

/// v17 명중 확률 `clamp(기본 + SPREAD × (명중 − 회피) ÷ (명중 + 회피 + SOFTENER), 5%, 95%)`의 폭과 완충 (D-138).
pub const HIT_CHANCE_SPREAD: f64 = 0.5;
pub const HIT_CHANCE_SOFTENER: f64 = 20.0;

/// v17 피해 하한: 공격이 아무리 막혀도 들어가는 비율 (%, D-138).
pub const DAMAGE_FLOOR_PERCENT: u64 = 20;

/// 진형 격자 열·행 수와 한 칸의 한 변 (단위, design/28). 칸 `(col, row)` 의 중심은 `(4·col+2, 4·row+2)`.
pub const FORMATION_COLS: u32 = 12;
pub const FORMATION_ROWS: u32 = 8;
pub const FORMATION_CELL: u32 = 4;
/// 아군이 놓을 수 있는 가장 큰 열 (D-052 A). 칸 중심이 도주 구역 안인 칸은 이 안에서도 뺀다.
pub const FORMATION_MAX_COL: u32 = 4;

/// 초당 틱 수 (200ms).
pub const TICKS_PER_SECOND: u32 = 5;
/// 틱 상한 (30초).
pub const MAX_TICKS: u32 = 150;
/// 전투 맵 가로·세로 (단위).
pub const MAP_WIDTH: f64 = 48.0;
pub const MAP_HEIGHT: f64 = 32.0;
/// 이동 속도 (단위/초).
pub const MOVE_SPEED: f64 = 3.0;
/// 근접 사거리 (단위).
pub const MELEE_RANGE: f64 = 1.5;
/// 테이밍 가능 거리 (단위). 테이밍 검증이 쓴다.
pub const TAMING_RANGE: f64 = 2.0;
/// 도주 구역 폭: 맵 경계에서 안쪽 (단위).
pub const FLEE_ZONE_WIDTH: f64 = 1.5;
/// 진형 칸을 놓을 수 있는 맵 경계 여백 (단위). 도주 구역 폭과 별개다: 칸 중심이 이 안이면 뺀다.
pub const FORMATION_EDGE_MARGIN: f64 = 3.0;
/// 시작 위치가 맵 좌우 경계에서 떨어진 거리 (도주 구역 밖이어야 한다).
pub const SPAWN_MARGIN: f64 = 6.0;

/// 일반 공격 간격 (틱, 1초).
pub const ATTACK_INTERVAL_TICKS: u32 = 5;
/// 기본 명중률. `clamp(기본 + 명중 − 회피 + 지형, 5%, 95%)`, 지형 보정은 없다.
pub const BASE_HIT_CHANCE: f64 = 0.75;
/// 명중·회피 점수 1 당 확률 변화.
pub const HIT_CHANCE_PER_POINT: f64 = 0.01;
pub const MIN_HIT_CHANCE: f64 = 0.05;
pub const MAX_HIT_CHANCE: f64 = 0.95;
/// 피해 = max(최소 피해, 공격 − 방어).
pub const MIN_DAMAGE: u32 = 1;

/// 프리셋별 후퇴 임계: 남은 HP 비율이 이 값 미만이면 틱마다 도주 확률이 생긴다 (D-016, 0 이면 도주 없음).
pub const RETREAT_BELOW_ATTACK: f64 = 0.0;
pub const RETREAT_BELOW_BALANCED: f64 = 0.2;
pub const RETREAT_BELOW_RETREAT: f64 = 0.5;
/// 프리셋별 플레이어 보호: 플레이어 캐릭터 HP 비율이 이 값 미만이면 그를 위협하는 적을 노린다.
pub const ATTACK_PROTECT_PLAYER_BELOW: Option<f64> = None;
pub const BALANCED_PROTECT_PLAYER_BELOW: Option<f64> = Some(0.5);
pub const RETREAT_PROTECT_PLAYER_BELOW: Option<f64> = Some(0.7);
/// 후퇴 프리셋은 대상이 이 거리 안에 들어올 때만 다가간다 (단위).
pub const RETREAT_ENGAGE_DISTANCE: f64 = 5.0;

/// 패배 시 HP 회복 비율 (최대 HP 대비).
pub const DEFEAT_HP_RECOVERY_RATIO: f64 = 0.3;
/// 패배 시 경험치 감소율.
pub const DEFEAT_EXPERIENCE_LOSS_RATIO: f64 = 0.1;
/// 틱 상한 판정에서 HP 비율 합이 같다고 보는 오차.
pub const HP_RATIO_EPSILON: f64 = 1e-9;
/// 이동 도착 판정 오차.
pub const RANGE_EPSILON: f64 = 1e-9;

/// 화염구: MP 소모, 재사용 대기(틱, 5초), 사거리(단위), 위력(공격력 대비 %).
pub const FIREBALL_MP_COST: u32 = 12;
pub const FIREBALL_COOLDOWN_TICKS: u32 = 25;
pub const FIREBALL_RANGE: f64 = 6.0;
pub const FIREBALL_POWER_PERCENT: u64 = 150;
/// 방패 방어: MP 없음, 재사용 대기(10초), 지속(3초), 방어 가산.
pub const GUARD_COOLDOWN_TICKS: u32 = 50;
pub const GUARD_DURATION_TICKS: u32 = 15;
pub const GUARD_DEFENSE_BONUS: u32 = 5;
/// 테이밍 시도 뒤 재사용 대기 (틱, 3초). 가능 거리는 `TAMING_RANGE`.
pub const TAME_COOLDOWN_TICKS: u32 = 15;

/// 도주 중 이동 속도 배율 (평소 대비). 1 미만이라 쫓아가 따라잡을 수 있다 (D-016, 가설).
pub const FLEE_SPEED_FACTOR: f64 = 0.7;
/// 틱당 도주 시작 확률의 상한 (HP 가 0 이고 사기도 0 일 때, 가설).
pub const FLEE_MAX_CHANCE_PER_TICK: f64 = 0.4;
/// 도주 압력에서 HP 부족분과 사기 하락분이 차지하는 비중 (합 1, 가설).
pub const FLEE_HP_WEIGHT: f64 = 0.5;
pub const FLEE_MORALE_WEIGHT: f64 = 0.5;
/// 사기 시작값과 상한.
pub const MORALE_MAX: f64 = 1.0;
/// 받은 피해가 최대 HP 의 전부일 때 줄어드는 사기 (가설).
pub const MORALE_LOSS_PER_DAMAGE_RATIO: f64 = 1.0;
/// 같은 편 유닛이 쓰러지거나 이탈할 때마다 남은 아군이 잃는 사기 (가설).
pub const MORALE_LOSS_ALLY_LOST: f64 = 0.15;
/// 틱당 사기 회복 (가설).
pub const MORALE_RECOVERY_PER_TICK: f64 = 0.002;

/// 자동 조종: 플레이어 HP 비율이 이 값 미만이고 근접한 적이 있으면 방패 방어를 쓴다 (D-017, 가설).
pub const AUTOPILOT_GUARD_BELOW: f64 = 0.5;
/// 자동 조종: 포획 대상 HP 비율이 이 값 이하일 때 테이밍을 시도한다 (D-017, 가설).
pub const AUTOPILOT_TAME_AT_OR_BELOW: f64 = 0.5;

/// 늑대 무리 사냥: 재사용 대기(틱), 위력(%). 표적 주변 근접 거리 안에 다른 아군이 있을 때 쓴다 (D-044 B, 가설).
pub const PACK_HUNT_COOLDOWN_TICKS: u32 = 50;
pub const PACK_HUNT_POWER_PERCENT: u64 = 140;
/// 숲멧돼지 돌진: 재사용 대기(틱), 발동 거리(단위), 이동 속도 배율, 첫 타 위력(%) (D-044 B, 가설).
pub const CHARGE_COOLDOWN_TICKS: u32 = 75;
pub const CHARGE_TRIGGER_RANGE: f64 = 4.0;
pub const CHARGE_SPEED_FACTOR: f64 = 2.0;
pub const CHARGE_POWER_PERCENT: u64 = 150;

/// 강타: MP 소모, 재사용 대기(틱, 6초), 위력(공격력 대비 %, design/21 배율 1.6~). 사거리는 근접이다.
pub const POWER_STRIKE_MP_COST: u32 = 8;
pub const POWER_STRIKE_COOLDOWN_TICKS: u32 = 30;
pub const POWER_STRIKE_POWER_PERCENT: u64 = 160;
/// 조준 사격: MP 소모, 재사용 대기(틱, 4초), 사거리(단위), 위력(%).
pub const AIMED_SHOT_MP_COST: u32 = 6;
pub const AIMED_SHOT_COOLDOWN_TICKS: u32 = 20;
pub const AIMED_SHOT_RANGE: f64 = 5.0;
pub const AIMED_SHOT_POWER_PERCENT: u64 = 130;
/// 숙련 단계(2~5)마다 더해지는 위력(%)과 사거리(단위).
pub const MASTERY_POWER_PERCENT: u64 = 10;
pub const MASTERY_RANGE_BONUS: f64 = 0.25;

/// 적이 쓰는 방패 방어의 방어 가산 (D-081, 가설). 플레이어(`GUARD_DEFENSE_BONUS`)보다 작다: 무리 전체가 쓰면 전투가 너무 늘어진다.
pub const ENEMY_GUARD_DEFENSE_BONUS: u32 = 3;

/// 치명타 피해 배율 (%). 치명타 확률은 개체 특성(`TraitEffects::crit_points`)과 능력치(`UnitCombat::crit_basis_points`)가 더해진다 (V2-A, D-138).
pub const CRITICAL_DAMAGE_PERCENT: u64 = 150;
/// 재사용 대기 감소 상한 (%): 특성을 아무리 쌓아도 이 값을 넘지 않는다.
pub const MAX_COOLDOWN_CUT_PERCENT: u32 = 80;
/// 확률 1(100%) 의 1/100 %p 값. 치명타 합산의 상한이다.
pub const CERTAIN_BASIS_POINTS: u32 = 10_000;

/// 적 도주를 종별 겁·태도로 가르고 포획 식에 겁 보정을 넣는 첫 규칙 버전. 이보다 낮은 기록은 옛 식으로 재생한다.
pub const TIMIDITY_RULE_VERSION: u32 = 20;
/// v20 틱당 도주 시작 확률의 기준 상한 (겁 50 일 때 압력 1 의 값, 가설).
pub const FLEE_MAX_CHANCE_PER_TICK_V20: f64 = 0.06;
/// 겁 값의 기준: 이 값이면 도주 확률 곱이 1 이다. 입력이 없는 적의 겁도 이 값이다.
pub const TIMIDITY_BASE: u32 = 50;
/// v20 도주 판정이 시작되는 HP 비율 (적 태도별, 가설): 적대, 자극받은 중립.
pub const FLEE_BELOW_HOSTILE: f64 = 0.15;
pub const FLEE_BELOW_PROVOKED: f64 = 0.35;

/// 유닛별 일반 공격 사거리·원거리 위치 잡기를 처음 적용하는 규칙 버전. 이보다 낮은 기록은 모두 근접 사거리로 재생한다.
pub const RANGE_RULE_VERSION: u32 = 24;
/// 직접 이동이 사거리 안·공격 대기 중에 대상에게 다가가지 않게 하는 규칙 버전. 이보다 낮은 기록은 옛 동작으로 재생한다.
pub const DIRECT_HOLD_RULE_VERSION: u32 = 25;
/// 틱 안 행동 순서를 민첩 순(동률은 시드 해시)으로 바꾼 첫 규칙 버전. 이보다 낮은 기록은 목록 순서로 재생한다.
pub const INITIATIVE_RULE_VERSION: u32 = 26;
/// 아군 도주 보정에 통솔 효과를 읽는 첫 규칙 버전. 이보다 낮은 기록은 통솔 보정 1.0 으로 재생한다.
pub const LEADERSHIP_RULE_VERSION: u32 = 27;
/// 스킬 계열 공격값(`AbilityGrant::attack`)을 읽는 첫 규칙 버전. 이보다 낮은 기록은 입력을 무시하고 유닛의 공격력을 쓴다.
pub const SKILL_FAMILY_RULE_VERSION: u32 = 28;
/// 활 단련 사거리 보정 한 단위의 길이 (단위): 1/4 칸.
pub const RANGE_QUARTER: f64 = 0.25;
/// 무기 계열 기본 일반 공격 사거리 (단위, D-901 가설). 아이템의 `attack_range` 가 있으면 그것이 우선한다.
pub const SWORD_ATTACK_RANGE: f64 = MELEE_RANGE;
pub const DAGGER_ATTACK_RANGE: f64 = MELEE_RANGE;
pub const STAFF_ATTACK_RANGE: f64 = 3.0;
pub const BOW_ATTACK_RANGE: f64 = 5.0;
/// 원거리 유닛이 물러날 때 맵 경계에서 도주 구역 안쪽으로 남기는 여백 (단위). 도주 구역에 들어가 이탈하지 않게 한다.
pub const RANGED_RETREAT_MARGIN: f64 = 0.5;
/// 아군 유닛에게 겁 곱 도주 식을 쓰는 첫 규칙 버전 (D-158 A). 이보다 낮은 기록은 옛 식(`FLEE_MAX_CHANCE_PER_TICK`)으로 재생한다.
pub const ALLY_FLEE_RULE_VERSION: u32 = 22;
/// 아군 틱당 도주 확률의 상한 (가설, 적 기준 상한 0.06 보다 높다: 보정이 곱해져도 이 값을 넘지 않는다).
pub const FLEE_MAX_CHANCE_PER_TICK_ALLY: f64 = 0.09;
/// 부대 사기 보정 `clamp(1 + (기준 − 평균) ÷ 100, 최소, 최대)` 의 기준 평균 사기(0~100)와 한도 (가설).
pub const ARMY_MORALE_PIVOT: f64 = 60.0;
pub const ARMY_MORALE_FLEE_MIN: f64 = 0.7;
pub const ARMY_MORALE_FLEE_MAX: f64 = 1.4;

/// 아군 부대 유닛이 순서 목록의 스킬을 전투에서 쓰는 첫 규칙 버전 (D-159 A). 이보다 낮은 기록은 아군 스킬 입력을 무시한다.
pub const ALLY_SKILL_RULE_VERSION: u32 = 23;
