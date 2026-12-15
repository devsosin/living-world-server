#!/usr/bin/env bash
# 어떤 git ref 의 시드와 실행 중 DB 의 `catalog` 차이를 보여 준다 (DB 는 읽기만 한다).
#   scripts/catalog-diff.sh [<git-ref>]     기본 HEAD
# 출력: <표> <id> <insert|update|retire>  — insert: 시드에만 있음 / update: 내용이 다름(또는 은퇴했다가 시드에 다시 있음) / retire: DB 에만 있음(적용하면 은퇴).
# 표는 `git show <ref>:catalog/seed/*.json` 의 파일이다. PR 이 develop 에 들어가기 전에는 DB 에 없으니, 열린 PR 의 시드를 이 명령으로 비교한다.
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=scripts/catalog-common.sh
. scripts/catalog-common.sh
need_root

ref=${1:-HEAD}
files=$(git ls-tree --name-only "$ref" catalog/seed/ | grep '\.json$' || true)
[ -n "$files" ] || { echo "catalog-diff: no seed files at $ref" >&2; exit 1; }

# 시드를 임시 표(`seed`)에 올린 뒤 DB 와 표별로 비교한다. 정규형이 아니어도 jsonb 로 풀어 읽는다. 마지막에 rollback.
{
  echo "begin;"
  echo "create temp table seed (tbl text, id text, data jsonb) on commit drop;"
  for f in $files; do
    t=$(basename "$f" .json)
    printf "insert into seed select '%s', coalesce(e->>'id', e->>'species'), e from jsonb_array_elements(\$seed\$" "$t"
    git show "$ref:$f"
    printf "\$seed\$::jsonb) as e;\n"
  done
  for f in $files; do
    t=$(basename "$f" .json)
    cat <<SQL
select '$t', coalesce(s.id, c.id),
       case when c.id is null then 'insert' when s.id is null then 'retire' else 'update' end
  from (select id, data from seed where tbl = '$t') s
  full join (select id, data, retired_at from catalog.$t) c on c.id = s.id
 where c.id is null
    or (s.id is null and c.retired_at is null)
    or (s.id is not null and (c.retired_at is not null or c.data <> s.data))
 order by 2;
SQL
  done
  echo "rollback;"
} | db_psql -At -F ' '
