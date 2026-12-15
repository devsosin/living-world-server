#!/usr/bin/env bash
# `catalog` 스키마만 덤프한다 (public 의 플레이어·월드 상태는 들어가지 않는다).
#   scripts/catalog-dump.sh [--raw] [-o <file>]     기본 출력 catalog/catalog.dump.sql
# 기본(stable): 시각(updated_at·applied_at·at·retired_at)을 고정값으로 바꾸고 행을 정렬해, 같은 내용이면 같은 파일이 된다
#   → 저장소에 커밋하는 덤프(시드의 파생물). 시드를 고친 PR 이 이 파일도 갱신한다(`scripts/verify.sh` 가 확인).
# --raw: 실제 시각을 그대로 담은 백업용 덤프 (커밋하지 않는다).
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=scripts/catalog-common.sh
. scripts/catalog-common.sh
need_root

raw=0
out=catalog/catalog.dump.sql
while [ $# -gt 0 ]; do
  case $1 in
    --raw) raw=1 ;;
    -o) out=$2; shift ;;
    *) echo "usage: $0 [--raw] [-o file]" >&2; exit 1 ;;
  esac
  shift
done

epoch="'1970-01-01 00:00:00+00'"
ts() { if [ "$raw" = 1 ]; then echo "$1"; else echo "$epoch::timestamptz"; fi; }
ts_null() { if [ "$raw" = 1 ]; then echo "$1"; else echo "case when $1 is null then null else $epoch::timestamptz end"; fi; }

# 한 표의 INSERT 문을 만든다: <표> <열 목록> <값 식 목록> <정렬>
inserts() {
  local table=$1 cols=$2 exprs=$3 order=$4
  db_psql -At -c "select format('INSERT INTO catalog.$table ($cols) VALUES (%s);', concat_ws(', ', $exprs)) from catalog.$table order by $order"
}

tables=$(db_psql -At -c "select table_name from information_schema.tables where table_schema = 'catalog' and table_name not in ('meta', 'changes') and table_type = 'BASE TABLE' order by 1")

dump() {
  echo "-- catalog 스키마 덤프 ($( [ "$raw" = 1 ] && echo raw || echo stable )). 생성: scripts/catalog-dump.sh — 직접 고치지 않는다."
  echo "-- 시드(catalog/seed)에서 만들어지는 파생물이다. public 스키마는 들어 있지 않다."
  db_pg_dump -n catalog --schema-only --no-owner --no-privileges \
    | grep -v -e '^-- Dumped ' -e '^\\restrict ' -e '^\\unrestrict ' -e '^-- Started on' -e '^-- Completed on'
  echo
  for t in $tables; do
    inserts "$t" "id, data, version, updated_at, retired_at" \
      "quote_literal(id), quote_literal(data::text) || '::jsonb', version, quote_literal($(ts updated_at)::text) || '::timestamptz', coalesce(quote_literal(($(ts_null retired_at))::text) || '::timestamptz', 'NULL')" "id"
  done
  inserts meta "singleton, catalog_version, content_hash, source_commit, applied_at" \
    "case when singleton then 'true' else 'false' end, catalog_version, quote_literal(content_hash), coalesce(quote_literal(source_commit), 'NULL'), quote_literal($(ts applied_at)::text) || '::timestamptz'" "singleton"
  inserts changes "version, table_name, id, op, before, after, at, source_commit" \
    "version, quote_literal(table_name), quote_literal(id), quote_literal(op), coalesce(quote_literal(before::text) || '::jsonb', 'NULL'), coalesce(quote_literal(after::text) || '::jsonb', 'NULL'), quote_literal($(ts at)::text) || '::timestamptz', coalesce(quote_literal(source_commit), 'NULL')" "version, table_name, id"
  cat <<'SQL'

-- 읽기 전용 역할 (migrations/0004 와 같다)
DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'catalog_reader') THEN
        CREATE ROLE catalog_reader NOLOGIN;
    END IF;
END
$$;
GRANT USAGE ON SCHEMA catalog TO catalog_reader;
GRANT SELECT ON ALL TABLES IN SCHEMA catalog TO catalog_reader;
ALTER DEFAULT PRIVILEGES IN SCHEMA catalog GRANT SELECT ON TABLES TO catalog_reader;
SQL
}

tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
dump > "$tmp"
mkdir -p "$(dirname "$out")"
chmod 644 "$tmp"
mv "$tmp" "$out"
trap - EXIT
echo "catalog-dump: wrote $out ($([ "$raw" = 1 ] && echo raw || echo stable))" >&2
