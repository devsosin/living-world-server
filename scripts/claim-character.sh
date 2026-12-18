#!/usr/bin/env bash
# 소유 없는 캐릭터를 계정에 묶는다 (POST /admin/accounts/{id}/claim-character, D-184). 자세한 설명: docs/admin-claim-character.md
# 사용: WORLD_ADMIN_TOKEN=<토큰> scripts/claim-character.sh <엔진 URL> <계정 ID> <캐릭터 번호>
# 토큰은 환경변수로만 받고 인자·프로세스 목록·출력에 나오지 않는다. 대상 서버는 URL 로 명시해야 한다 (기본값 없음).
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "usage: WORLD_ADMIN_TOKEN=... $0 <engine-url> <account-id> <character-id>" >&2
  exit 2
fi
url="${1%/}"
account="$2"
character="$3"
: "${WORLD_ADMIN_TOKEN:?WORLD_ADMIN_TOKEN 이 필요하다}"
case "$character" in '' | *[!0-9]*) echo "캐릭터 번호는 숫자여야 한다" >&2; exit 2 ;; esac
case "$account" in '' | *[!A-Za-z0-9._~-]*) echo "계정 ID 는 영숫자와 ._~- 만 쓴다" >&2; exit 2 ;; esac

# 헤더를 설정 파일(stdin)로 넘겨 토큰이 명령줄에 남지 않게 한다.
printf 'header = "Authorization: Bearer %s"\n' "$WORLD_ADMIN_TOKEN" |
  curl --silent --show-error --fail-with-body --config - \
    --request POST \
    --header 'Content-Type: application/json' \
    --data "{\"character_id\": ${character}}" \
    "${url}/admin/accounts/${account}/claim-character"
echo
