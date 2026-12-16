# AI 녹화·재생 (D-115·D-117)

시험과 고배속(1000~3000배) e2e 는 실호출 없이 `AI_MODE=replay`(또는 `mock`)로만 돈다. 키는 사람이 붙여 몇 번만 녹화한다.

## 모드

- `off`: AI 를 부르지 않는다(기본).
- `mock`: 결정적 모의 응답. 폴더도 키도 필요 없다.
- `replay`: `LLM_REPLAY_DIR` 의 스냅샷만 읽는다. 실호출 없음, 키 불필요. 폴더가 없으면 시작이 실패하고(`ReplayDirMissing`), 요청에 맞는 스냅샷이 없으면 그 호출이 `NoRecording`(계층·prompt_version 표시)으로 실패한다(→ 폴백).
- `record`: 실호출하며 응답을 `LLM_REPLAY_DIR` 에 저장한다. 사람이 손으로만 쓴다.
- `live`: 실호출.

## 스냅샷 한 벌 녹화하기 (한 번만)

1. `AI_LLM_CONFIG` 에 라우팅 파일(`config/llm.example.toml` 참고)을 두고, 공급자 키는 환경변수(`OPENAI_API_KEY` 등)로만 준다. 키 값을 파일·명령 기록에 남기지 않는다.
2. 녹화 폴더를 정한다. 저장소 안이면 `ai-snapshots/`.
3. 시나리오(시험 월드·고정 시드)를 한 번 돌린다:

   ```sh
   AI_MODE=record LLM_REPLAY_DIR=ai-snapshots AI_LLM_CONFIG=config/llm.toml \
     cargo run -p world-engine   # 또는 ai-worker
   ```
4. 이후 시험·e2e:

   ```sh
   AI_MODE=replay LLM_REPLAY_DIR=ai-snapshots cargo run -p world-engine
   ```

요청 해시에 prompt_version·system·messages·스키마·thinking·max_output_tokens·공급자·모델이 들어간다. 프롬프트·모델을 바꾸면 해시가 달라지므로 3번을 다시 한다. 스냅샷에는 키·헤더 값이 없다(`snapshots_hold_no_key_values` 시험).
