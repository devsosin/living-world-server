# living-world-server — Rust workspace for the "Living World" AI text RPG

Server side of a persistent shared world. Public, MIT. Skeleton stage: crates and apps exist, no game logic yet. Workspace context: this repo is `server/` in the Living World workspace; paths marked *(workspace)* are outside this repo.

## Stack

| Area | Choice |
|---|---|
| Language / toolchain | Rust (edition 2024, `rust-toolchain.toml`), host `cargo` |
| Shape | Cargo workspace, 4 deploy units (apps) + 5 lib crates |
| HTTP / DB (planned) | Axum + SQLx + PostgreSQL 16, SQLx migrations in root `migrations/` (not created yet) |
| AI / LLM | adapters in Rust (`ai-client`), no separate Python server; output is validated before use |
| Package names | `living-world-<crate>` for libs, app crates use their folder name |

## Structure

```text
Cargo.toml   # [workspace] members, [workspace.dependencies], [workspace.lints]
clippy.toml  # harness clippy settings
crates/      # libs
  domain/      # entities, world state, event types
  rules/       # combat, capture, movement, probability — pure, no I/O
  protocol/    # Command / Job / Result / Event contracts
  storage/     # DB, outbox, job queue (no DB code yet)
  ai-client/   # LLM API adapter, response schemas (no HTTP yet)
tools/       # dev tools (catalog-fmt: seed normaliser, catalog-apply: seed → DB, battle-bench: 전투 틱 성능 측정, ai-scenario: PHASE 3 엔진+워커 시나리오 시험)
catalog/seed/ # catalog source of truth, one JSON file per table (design/27)
apps/        # bins (one deploy unit each)
  world-engine/      # auth, world actors, resolution, state commits, API/WebSocket
  ai-worker/         # AI calls, narration/strategy generation
  sim-worker/        # large battles, regional simulation
  scheduler-worker/  # submits expired scheduled events as commands
scripts/verify.sh    # local merge gate
```

Dependency direction (lib crates point down, apps point at libs, never at each other):

- `domain` depends on no workspace crate.
- `rules` → `domain` only. **Pure**: no I/O, no clock, no randomness source of its own, so results are deterministic and testable.
- `protocol` → `domain` + `rules` (only to convert `rules::battle` types to wire types; no logic).
- **A bin crate never depends on another bin crate**; shared code moves into a lib crate (CLEAN_ARCHITECTURE §7).
- Storage and AI crates know no web framework (no Axum types); HTTP stays in `world-engine`.

Authority rules (specs: `docs/design/13-server-architecture.md`, `14-server-concurrency.md`, `15-data-and-contracts.md`, `07-ai-layers.md`, all *(workspace)*; change docs first, then code):

- **Only `world-engine` validates and commits authoritative state**, exactly once. `ai-worker`, `sim-worker` and `scheduler-worker` compute or propose and **submit results/commands** to it; they never write world state themselves.
- **AI only proposes**: parse into typed structures, validate against `rules` before commit. Never trust unvalidated AI output.
- Never edit an applied SQLx migration (sqlx rejects the checksum). Do not commit `target/`.

## Code rules

Code rules: harness `docs/rust/CODE_STYLE.md` and `CLEAN_ARCHITECTURE.md` (`docs/REPO_ARCHITECTURE.md` wins for layout, none exists yet). Follow them; do not restate them here.
Find before you create: constants, helpers and external clients live under fixed names — grep `crates/*/src/<domain>/constants.rs`, `src/constants.rs`, `src/support/`, `src/integrations/` (CLEAN_ARCHITECTURE §8).
Before a new feature or domain, look at an existing one of the same kind and follow its folder structure.

- Apps: thin `main.rs` (config, runtime, logging, shutdown), logic in `lib.rs` modules; config from environment variables, fail fast on missing keys; non-zero exit on failure (CLEAN_ARCHITECTURE §3 "Executable").
- Item order per CODE_STYLE §7 (`harness:code-order` skill): inner docs → `mod` → `use` → const/static → one block per type (definition → impl → trait impls → functions it calls) → `#[cfg(test)] mod tests` last. `use` at the top, no long paths in code, no glob imports.
- Lints: `[workspace.lints]` in `Cargo.toml` (harness `lints.toml` set, plus `unsafe_code = "forbid"`) and `clippy.toml`; every member has `[lints] workspace = true`. Library-only lints (`missing_docs`, `print_stdout` …) stay off until a crate becomes a published lib.
- Docs and comments in the code are Korean (existing skeleton); identifiers English.

## Branches

`develop` (default branch) ← work branches `<type>/<id>-<summary>`; PRs target `develop`. Release: PR `develop` → `deploy`, then PR `deploy` → `main` with no other changes. No GitHub Actions: CI is local only, deployment is out of scope.

## Checks

| Command | What |
|---|---|
| `scripts/verify.sh` | **full**: all of the below in order (incl. `cargo run -p catalog-fmt -- --check`), slow tests and DB tests included; prints the PR body summary |
| `scripts/verify.sh --quick` | **per-PR**: fmt, clippy, catalog-fmt, tests without slow ones, item order; slow group only for its own changed crate, DB steps only when `crates/storage`, `migrations/` or `catalog/` changed |
| `scripts/verify.sh --changed-db` | full tests, but the DB steps only under that same changed-files rule (`--quick` implies it) |
| `scripts/catalog-check.sh [--update]` | seed → fresh DB → dump must equal `catalog/catalog.dump.sql`; part of verify.sh DB step; `--update` after a seed change |
| `cargo fmt --all --check` | format |
| `cargo clippy --workspace --all-targets -- -D warnings` | lint |
| `cargo test --workspace` | tests |
| `harness:code-order` skill on `crates apps` | item order; a reorder is its own `style:` commit |

Verification policy (the same suite must not run 4–6 times per batch). No CI runs on PRs; the summary of the script goes into the PR body.

| When | Run |
|---|---|
| Per PR, before opening and after each push | `scripts/verify.sh --quick` |
| Once per batch on the combined branches, and once after the merges into `develop` | full `scripts/verify.sh` |
| Release PR `develop` → `deploy` | full `scripts/verify.sh` |
| Merge task | do **not** re-run a PR's tests when its branch already passed and `develop` has not moved since; re-run (quick) only after a conflict resolution or when `develop` moved under it. The full run after the last merge still happens |

Slow tests: phase scenarios, simulations and balance tables (≥ ~4 s each) are marked `#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]`; packages `living-world-rules`, `world-engine`, `ai-scenario` declare `slow = []`. Plain `cargo test --workspace` skips them (~7 s); `cargo test --workspace --features living-world-rules/slow,world-engine/slow,ai-scenario/slow` runs them (what the full verify does). Mark a new test that takes ≥ ~4 s the same way. DB tests (`#[ignore = "needs PostgreSQL …"]`) run in parallel (`#[sqlx::test]` gives each its own database) via the `DB tests` step only; other `#[ignore]` tests are manual measurement tables.

Refactoring: clippy → find references → `ponytail:ponytail-audit` (Skill tool) → Graphify only if needed (output in `/tmp`).

## Issues

- Follow the `harness:github-issue` skill as-is; this repo's config is `.claude/github-issue.yml` (prefix `SRV`, base `develop`). Large work is an epic with sub-issues (`--parent`); one issue = one PR.
- Cross-repo work: an epic in the repo that owns most of it, with a sub-issue in each repo; link the `docs/design/…` file. Design changes get their docs sub-issue first.
- Labels, milestones and templates come from the config and the repo (`.github/` arrives with branch `chore/github-issue-setup`); no separate rule set here.
