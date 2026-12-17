# 릴리스 노트

## 스탯 체계 (design/33, RULE_VERSION 17) — 저장된 캐릭터가 초기화된다

- **이 빌드는 저장된 캐릭터를 초기화한다** (D-140 A, 소유자 결정). 이행 경로는 없다. 옛 스탯 체계로 저장된 월드는 불러오지 않고 시작을 멈춘다(`LegacyCharacter` 오류, 자동 삭제 없음).
- 테스트 서버(8702): `play-test/reset.sh` 로 새 월드를 만든다.
- 실서버(8701): 에이전트는 초기화하지 않는다. 소유자가 `play/` 를 직접 갱신(저장소 비움)한 뒤 다시 띄운다. `play/refresh.sh`(데이터 유지)만 하면 엔진이 시작하지 않는다.
- 전투 기록: 규칙 버전 16 이하의 기록은 옛 명중·피해 식으로 다시 돌려 확인한다(`BattleConfig::rule_version`, 설정에 버전이 없는 옛 기록은 16). 15 이하는 재생을 지원하지 않는다.
- 규칙 버전 17 이 바꾼 것: 명중 확률 비율식, 피해 하한(공격의 20%), 레벨 상한 999와 새 경험치 곡선, 능력치 식(스탯 4종). 치명타·공격 속도·이동 속도의 전투 반영은 후속 이슈(#354, #365)에서 같은 17 에 더한다.

## 부대 유닛의 스탯 (design/33, SRV-366) — 호환되는 추가

- 새로 고용한 용병(시드 프리셋 `base_stats`)과 포획 몬스터(종 `base_stats`)는 플레이어처럼 4종 스탯(힘·체력·민첩·지능)을 갖고 희귀도(`common`·`rare`·`epic`·`legendary`)에 따라 자란다. 시트가 없는 옛 유닛은 그대로 동작한다(이행 없음).
- 행동 `allocate_unit_stat`: `target_id` = 유닛 ID, `choice_id` = 스탯 ID, `amount` 생략 또는 1. 이벤트 `unit_stat_allocated`. 전투 중 `IN_BATTLE`, 던전 안·시트 없음·상한 닿음 `INVALID_ACTION`, 모르는 유닛 `TARGET_NOT_FOUND`, 포인트 없음 `NO_UNSPENT_POINTS`.
- 스냅샷 `army.units[]`: 시트가 있는 유닛에만 `rarity`·`base_stats`·`growth_milli`·`allocated`(평평한 필드), `stat_entries[]`, `unspent_points`가 더해진다. 시트 없는 유닛의 JSON은 이전과 같다.
- 용병 고용: 희귀도는 서버가 해시로 정하고(75/20/4.5/0.5%) 계약금·일급에 ×1/1.6/2.5/4 가 곱해진다. 시트가 있는 용병·포획 몬스터는 전투 승리 경험치를 받아 레벨이 오른다. `RULE_VERSION` 은 그대로다.

## 용병·사병 직업과 승급 (design/33, SRV-368) — 호환되는 추가, 새 마이그레이션 0012

- **마이그레이션 `0012_catalog_unit_jobs.sql`**(새 카탈로그 표 `catalog.unit_jobs`)이 있다. 엔진은 시작할 때 `storage.migrate()` 로 마이그레이션을 먼저 적용하고 그 직후 시드를 `catalog` 에 적용해 DB 에서 카탈로그를 읽는다. 그래서 보통은 refresh 만으로 충분하다. 마이그레이션이 적용되지 않은 DB 로 시드 적용만 하면(`catalog-apply` 를 옛 DB 에 직접 돌리는 경우) `catalog.unit_jobs` 가 없어 적용이 실패하고 엔진은 시작하지 않는다(조용히 비어 있지 않다). 이 표가 비면 주점 프리셋의 직업을 못 찾아 검증이 실패한다. 먼저 `migrate` 를 돌린다.
- 직업 표 `catalog/seed/unit_jobs.json` 12행: 4개 라인(`sword` 검사→기사→근위기사, `shield` 방패병→중장병→철벽수호병, `scout` 척후병→추적자→그림자, `magic` 견습 마법사→마법사→대마법사) × 3단계. 용병 직업은 고용 때 정해지고 라인 밖 변경은 없다. 주점 프리셋은 `job`(1단계 행 ID)을 가리키고 프리셋 자체의 `base_stats`·`growth_milli` 는 없어졌다(직업 행이 단일 출처). 주점 후보에 `apprentice_mage`(견습 마법사, 요구 레벨 4)가 더해졌다.
- 행동 `promote_unit`(`target_id` = 유닛 ID): 같은 라인의 다음 단계로 승급. 유닛 레벨 100(2단계)·400(3단계) 이상, 골드 `cost × 희귀도 가격 배율(×1/1.6/2.5/4)`. 희귀도가 최종 단계를 정한다(일반 2, 그 밖 3). 거절: `IN_BATTLE`, `INVALID_ACTION`(던전 안·직업 없음·끝 단계·희귀도 상한), `TARGET_NOT_FOUND`, `LEVEL_TOO_LOW`, `NOT_ENOUGH_GOLD`. 이벤트 `unit_promoted`. 새 거절 코드는 없다.
- 스냅샷 `army.units[]`: 직업이 있는 유닛에 `job`(`id`·`line`·`tier`·`name`·`max_tier`·`next?`)이 더해진다. 평평한 필드로 `job_id` 도 나간다(저장 키). 직업 없는 유닛(옛 용병·포획 몬스터)의 JSON 은 이전과 같다.
- 주점 후보 `tavern.candidates[]`: 직업이 있는 후보에 `rarity`·`job`·`base_signing_fee`·`base_wage`·`base_stats`·`initial_stats` 가 더해진다. **`signing_fee`·`wage` 는 희귀도 배율을 곱한 실제 값**이 되고 `blocked` 와 `recruit_mercenary` 가 같은 값을 쓴다(#366 의 어긋남 수정). 희귀도는 월드 시드·후보·칸·다음 유닛 ID 의 순수 함수라 고용 전에 정확히 보이고 천장은 없다. 다른 행동으로 유닛 ID 가 소비되면 값이 바뀐다.
- `RULE_VERSION` 18 그대로, 전투 코드·결과 변화 없음.

## 주점 가챠식 고용 (소유자 2026-12-17, SRV-409) — 주점 계약 변경, 카탈로그 시드 변경

- 주점 후보에서 `rarity`·`job`·`stats`·`base_stats`·`initial_stats`·`base_signing_fee`·`base_wage` 가 빠진다. 확률표도 클라이언트에 내려 주지 않는다(75/20/4.5/0.5% 는 서버 안 규칙 상수이고 천장은 없다). `signing_fee`·`wage` 는 희귀도와 무관한 프리셋 값이고, 고용한 유닛의 일급만 희귀도 배율(×1/1.6/2.5/4)을 곱해 고용 뒤에 정해진다. 계약금은 늘 프리셋 값 그대로다.
- 희귀도와 직업은 고용을 확정할 때 월드 시드에서 시작하는 난수(저장·복원되는 `world.rng`)에서 굴린다. 같은 월드·같은 순서의 고용은 늘 같은 결과이고, 유닛 ID 와는 무관하다(#409). 거절된 요청은 난수를 쓰지 않는다.
- 시드 주점은 직업이 보이지 않는 후보 둘(`wanderer` 떠돌이 용병·레벨 2, `veteran` 노련한 용병·레벨 4)이다. 프리셋의 새 필드 `rolled_job` 이 참이면 고용 때 1단계 직업(검·방패·척후·마법)을 굴리고 유닛 이름은 그 직업의 이름이 된다.
- 고용 결과 이벤트 `unit_recruited.unit` 이 굴린 `rarity`(평평한 필드)와 `job`(직업 표시)을 싣는다.
- 카탈로그 시드가 바뀌었다(`catalog/seed/taverns.json`). 보통은 refresh 로 적용된다. `RULE_VERSION` 은 그대로다.

## 수련은 접속 중에만, 수련 활동표 시드화 (design/34 D-144·D-146, SRV-404·405) — 새 마이그레이션 0013

- **마이그레이션 `0013_catalog_training.sql`**(새 카탈로그 표 `catalog.training`). 엔진이 시작할 때 마이그레이션 → 시드 적용 순서라 보통은 refresh 만으로 충분하다. `RULE_VERSION` 은 그대로이고 임계 값도 이전과 같다(허수아비 100타 = 힘 +1 등).
- 수련 활동표(출처별 스탯·임계 `threshold`·전투 상한 `battle_cap`·장소 제한 `locations`)가 `catalog/seed/training.json` 8행으로 옮겨졌다. 단련(passive) 정의는 코드 상수로 남는다.
- **접속 기준**: 월드 요청(스냅샷·행동·이벤트·미리보기)이나 WebSocket 프레임(pong 포함)이 올 때마다 신호가 남고, 마지막 신호가 120초 이내면 접속이다. 수련·단련은 접속 중의 활동만 센다. 접속 중에 끝난 전투(자동 조종 포함)는 100%, 접속이 끊긴 채 끝난 전투는 0이다. 이동은 신호가 덮은 시간과 겹친 구간만 센다. 휴식·대기는 원래 0이다.
- 클라이언트 계약 변경은 없다.

## 자동 수련 `start_training`·`stop_training` (design/34 C, D-145·D-149, SRV-405, 클라이언트 #303) — 호환되는 추가

- 새 행동 `start_training`·`stop_training`(대상·본문 필드 없음). 서버가 정착지 훈련장 허수아비를 쿨다운 간격으로 대신 친다(지팡이는 지능, 그 밖의 근접은 힘; 활은 거절). 둘 다 상태에 대해 멱등이고 **`expected_state_version` 을 보지 않는다**(서버가 스스로 올리는 버전 때문에 409 가 나지 않게). 켜 있는 동안 `train_dummy` 는 `INVALID_ACTION`. `train_dummy`(한 번 치기)는 그대로 남는다.
- 타격마다 이벤트·`state_version` 상승이 없다(자동 타격은 버전을 올리지 않는다). 대신 요약 이벤트 `training_progress`(`kind`·누적 `hits`·`gained`[+1 이 난 스탯]·`stopped`)가 **켤 때, 5타(6배속 실제 5초)·실제 5초마다, 멈출 때** 한 번씩 온다. 클라이언트는 이 이벤트가 오면 스냅샷을 다시 받아 막대를 갱신한다. +1 이 나면 `stat_trained` 도 평소처럼 온다.
- 스냅샷 `character.auto_training`(`kind`·`hits`·`gained`)이 켜 있는 세션을 보이고(없으면 빠진다), `available_actions` 에 켜 있으면 `stop_training`, 꺼져 있고 훈련장이 있으면 `start_training` 이 든다.
- `stopped` 이유: `manual`, `stamina_empty`, `left_settlement`, `disconnected`(신호 30초 끊김), `stat_capped`, `day_cap`, `battle_started`, `moving`, `resting`, `weapon_changed`. 스태미나 부족·상한·일 상한·전투·이동·쉬는 중에는 켜지 못한다(`INVALID_ACTION`·`IN_BATTLE`).
- 세션은 저장하지 않는다: 서버가 다시 뜨면 꺼진다.

## 유닛 스킬 사용과 순서 (design/34 H-3, SRV-431, D-159 A, RULE_VERSION 23) — 전투 규칙 변경, 호환되는 계약 추가

- 용병·병사(직업이 있는 유닛)가 전투에서 카탈로그 스킬을 쓴다: 마법 `fireball`·검 `power_strike`·척후 `aimed_shot`·방패 `guard`. 2·3단계는 칸만 늘고 새 스킬은 후속이다. 포획 몬스터의 고유 스킬은 지금처럼 자동이다.
- 각 틱 순서 목록에서 처음 쓸 수 있는 스킬(MP·재사용 대기·적 스킬과 같은 조건)을 쓰고, 없으면 일반 공격이다. 유닛 MP 는 `6 + 3×지능`(전투마다 가득), 스킬 비용만큼 줄어든다. MP 를 쓴 스킬 사용은 마법 라인 주특기 카운터에 센다(전투당 15회, D-147 그대로). 검 주특기(근접 적중)는 스킬 적중도 일반 적중처럼 센다.
- 행동 `set_unit_skill_order`: `target_id` = 유닛 ID, `skills` = 켜 둔 스킬 ID 를 쓸 순서대로. 생략하면 라인 기본 순서로 되돌리고 `[]` 는 모든 스킬을 끈다. 그 라인이 허용하지 않는 스킬·중복·칸 초과는 `INVALID_ACTION`, 모르는 유닛은 `TARGET_NOT_FOUND`, 직업이 없는 유닛(포획 몬스터 포함)은 `INVALID_ACTION`. 전투 중에는 못 쓴다(다음 전투부터 적용). 새 거절 코드는 없다.
- 이벤트: `state_changed` 의 새 원인 `unit_skill_order_set { unit_id, skills }`.
- 스냅샷 `army.units[]`: 직업이 있는 유닛에 `skill_order`(켜 둔 순서, 정하지 않았으면 기본), `skill_options`(넣을 수 있는 스킬), `skill_slots`(칸 수 = 단계)가 더해진다. 포획 몬스터는 없다.
- `RULE_VERSION` 23: 22 이하 기록은 아군 스킬 입력을 무시해 그대로 재생한다. 22 는 아군 도주(SRV-428)이고, 병합 순서가 최종 번호를 정한다.
