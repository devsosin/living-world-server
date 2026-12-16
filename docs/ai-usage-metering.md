# AI 사용량 계량 (D-118, SRV-177)

- 호출마다 llmapi 가 남기는 기록을 (날짜, 계층, 공급자, 모델, 모드)별 일 합계로 쌓는다: 호출 수·실패·폴백·토큰·비용(micro-USD)·지연 합/최댓값. 날짜는 UTC 실제 날짜다(서버 배속과 무관).
- `AI_PRICE_TABLE` 이 가리키는 단가 파일(`config/llm-prices.example.toml`)로 비용을 **호출 당시** 계산해 쌓는다. 단가를 바꿔도 과거 집계는 변하지 않는다. 단가 없는 live 호출은 `unpriced_calls`, `replay`·`mock` 은 비용 0 + `simulated_calls`.
- ai-worker 가 30초마다 DB `ai_usage_daily` 에 더한다(DB 가 없으면 메모리에만 있다). 실패하면 다음 주기에 다시 보낸다.
- `GET /api/ai/status` 의 `by_layer.<계층>.today`·`month`, 월간 요약은 `GET /api/ai/usage?month=YYYY-MM`.
