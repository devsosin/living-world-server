# AI 사용량 계량 (D-118, SRV-177)

- 호출마다 llmapi 가 남기는 기록을 (날짜, 계층, 공급자, 모델, 모드)별 일 합계로 쌓는다: 호출 수·실패·폴백·토큰·비용(micro-USD)·지연 합/최댓값. 날짜는 UTC 실제 날짜다(서버 배속과 무관).
- `AI_PRICE_TABLE` 이 가리키는 단가 파일(`config/llm-prices.example.toml`)로 비용을 **호출 당시** 계산해 쌓는다. 단가를 바꿔도 과거 집계는 변하지 않는다. 단가 없는 live 호출은 `unpriced_calls`, `replay`·`mock` 은 비용 0 + `simulated_calls`.
- ai-worker 가 30초마다 DB `ai_usage_daily` 에 더한다(DB 가 없으면 메모리에만 있다). 실패하면 다음 주기에 다시 보낸다.
- `GET /api/ai/status` 의 `by_layer.<계층>.today`·`month`, 월간 요약은 `GET /api/ai/usage?month=YYYY-MM`.

## 호출 한도 설정 (환경변수, 모두 선택)

값은 가설 기본값이고 소유자가 검토한다 (docs#55). 값이 틀리면 시작하지 않는다.

- `AI_TOKEN_BUDGET` 24시간 총 토큰 (기본 200000), `AI_BUDGET_SHARES` 계층 몫 `세계,수장,개별` (기본 `10,20,70`)
- `AI_BREAKER_FAILURES` (5), `AI_BREAKER_OPEN_SECS` (300)
- `AI_TIMEOUT_STRATEGIC_SECS` (20), `AI_TIMEOUT_INDIVIDUAL_SECS` (8)
- `AI_INTERVAL_CHIEF_SECS` (60), `AI_INTERVAL_WORLD_SECS` (300)
- `AI_MAX_CONCURRENT` 프로세스당 동시 호출 상한 (4). 넘으면 기다리지 않고 폴백(`Busy`)한다.
- `AI_TIERS` 호출을 허용할 계층 `world,chief,npc` 중 쉼표로 (기본 모두). 고르지 않은 계층은 호출 없이 템플릿으로 간다(폴백으로 세지 않는다).
- `AI_BUDGET_USD` 프로세스당 실호출 비용 상한 USD (예: `0.30`, 기본 없음). 단가 파일(`AI_PRICE_TABLE`)로 센 비용이 닿으면 더 부르지 않고 템플릿으로 간다(`SpendCapReached`, 폴백으로 센다). 동시 호출은 진행 중인 몫만큼 넘길 수 있다.
- `AI_AUTH_COOLDOWN_SECS` (600): 공급자 키가 거부(401/403)되면 이 시간 동안 그 공급자를 건너뛰고 등급의 폴백으로 바로 간다. 지나면 한 번 다시 시도하고, 통과하면 건너뛰기를 풀며 다시 거부되면 쿨다운을 새로 시작한다. 남은 시간은 `GET /api/ai/status` 의 `provider_skip`.
- AI 사건 상한(24시간 2건)은 순수 규칙 크레이트(`rules::events::constants`)의 상수로 남아 있다.

## 관리자 읽기 경로 보호

`GET /api/ai/usage`·`/api/ai/proposals` 는 최소 가드가 있다 (전체 관리자 인증은 PHASE 4 #313): `WORLD_ADMIN_TOKEN` 이 있으면 `Authorization: Bearer <토큰>` 이 필요하고, 없으면 루프백(127.0.0.1·::1) 접속만 허용한다 (도커 안에서는 호스트 접속이 루프백이 아니므로 토큰을 정한다). `/api/ai/status` 는 그대로 열려 있다.
