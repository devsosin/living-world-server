#!/usr/bin/env bash
# `catalog` 스키마를 통째로 지우고 덤프로 되살린다. `public` 은 건드리지 않는다 (한 트랜잭션, 실패하면 그대로).
#   scripts/catalog-restore.sh [<file>]     기본 catalog/catalog.dump.sql
# 실행 중인 엔진은 시작 때 읽은 카탈로그를 계속 쓴다: 복원 뒤 엔진을 다시 시작(refresh)해 반영한다.
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=scripts/catalog-common.sh
. scripts/catalog-common.sh
need_root

file=${1:-catalog/catalog.dump.sql}
[ -f "$file" ] || { echo "catalog-restore: $file not found" >&2; exit 1; }
{
  echo "SET client_min_messages = warning;"
  echo "DROP SCHEMA IF EXISTS catalog CASCADE;"
  cat "$file"
} | db_psql -1 -o /dev/null
echo "catalog-restore: restored catalog schema from $file into $CONTAINER" >&2
