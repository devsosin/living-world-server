#!/usr/bin/env bash
# 시드 `catalog/seed/scenes.json` 의 모든 자산 이름이 `docs/design/prompts/assets.json` 의 id 에 있는지 대조한다 (design/30 1절).
# 서버가 없는 이름을 보내지 않게 하는 점검이다. 반대(매니페스트에 있고 서버가 안 쓰는 이름)는 허용한다.
#
# assets.json 은 비공개 docs 저장소에 있다: ASSETS_JSON 환경 변수, 없으면 워크스페이스의 `../docs/design/prompts/assets.json`
# (저장소 루트·워크트리 모두 찾는다). 어디에도 없으면 건너뛴다고 알리고 0 으로 끝낸다 (docs 가 없는 클론).
set -euo pipefail

ROOT=$(git rev-parse --show-toplevel)
COMMON=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
REL=docs/design/prompts/assets.json
ASSETS=${ASSETS_JSON:-}
if [ -z "$ASSETS" ]; then
  for base in "$ROOT/.." "$COMMON/.."; do
    [ -f "$base/$REL" ] && { ASSETS="$base/$REL"; break; }
  done
fi
if [ -z "$ASSETS" ] || [ ! -f "$ASSETS" ]; then
  echo "check-asset-names: SKIPPED — $REL not found (set ASSETS_JSON)"
  exit 0
fi

node - "$ASSETS" "$ROOT/catalog/seed/scenes.json" <<'JS'
const fs = require('fs');
const [assetsPath, seedPath] = process.argv.slice(2);
const ids = new Set();
const walk = (value) => {
  if (Array.isArray(value)) value.forEach(walk);
  else if (value && typeof value === 'object') {
    if (typeof value.id === 'string') ids.add(value.id);
    Object.values(value).forEach(walk);
  }
};
walk(JSON.parse(fs.readFileSync(assetsPath, 'utf8')));
const missing = [];
for (const row of JSON.parse(fs.readFileSync(seedPath, 'utf8'))) {
  for (const name of row.art) if (!ids.has(name)) missing.push(`${row.id}: ${name}`);
}
if (missing.length > 0) {
  console.error(`check-asset-names: assets.json 에 없는 자산 이름 ${missing.length}개`);
  for (const line of missing) console.error(`  ${line}`);
  process.exit(1);
}
console.log(`check-asset-names: scenes.json 의 자산 이름이 모두 assets.json 에 있다 (${ids.size}개 중)`);
JS
