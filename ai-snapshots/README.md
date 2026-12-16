# AI 재생 스냅샷

`AI_MODE=replay` 가 읽는 녹화 폴더 (D-115·D-117). 키 없이 시험·고배속 e2e 를 돌리는 데 쓴다.

```text
ai-snapshots/
  README.md      이 파일
  e2e/           실서버 e2e(scripts/e2e-server.sh)가 재생하는 한 벌. 시드 7·2000배 기준으로 녹화한다
```

- 녹화: `scripts/ai-record.sh` (사람이 키를 붙여 한 번). 방법과 명령은 `docs/ai-record-replay.md`.
- 재생: `scripts/e2e-server.sh` (기본 `replay`). 폴더가 비면 `mock` 으로 내려 띄운다.
- 스냅샷에 없는 요청(프롬프트·모델·월드 상태가 달라진 경우)은 `NoRecording` 으로 실패하고 템플릿으로 진행한다. 멈추지 않는다.
- 스냅샷에는 키·헤더 값이 없다 (`snapshots_hold_no_key_values` 시험). 그래도 올리기 전에 한 번 훑어 본다.
