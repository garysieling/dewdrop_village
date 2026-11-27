---
name: tickets
description: File GitHub issues for requested features/bugs — grounded in the codebase, labeled, with testing steps
---

File GitHub issues for the dewdrop_village repo (`garysieling/dewdrop_village`) from a list of feature/bug requests. Each ticket must be grounded in the actual code and include concrete testing steps — not generic advice.

## Workflow

1. **Verify tooling**: `gh auth status` and `git remote -v`. Repo is `garysieling/dewdrop_village`.
2. **Dedupe**: `gh issue list --state all --limit 100` — don't file tickets for things already tracked.
3. **Ground each ticket in the code** before writing it. For every item, spend a few greps/reads finding the real subsystems, files, and existing scaffolding it touches (e.g. `session/map.rs`, `session/friendship.rs`, `dewdrop-client/src/record.rs`). Mention concrete paths/symbols in the ticket so whoever picks it up doesn't start from zero. If something may already exist, say so in the ticket (audit-first framing).
4. **Labels**: ensure these exist (`gh label create <name> --color <hex> --description "..."`, ignore "already exists" errors):
   - `enhancement` (#0e8a16) — default for features
   - `bug` (#d73a4a) — broken behavior
   - `ui` (#1d76db) — client/UI work
   - `art` (#fbca04) — needs new sprites/art
   - `audio` (#6f42c1) — sound/music
   Apply 1–2 per issue.

   **Queue labels** — every ticket also gets exactly one `queue-N` label, N in 1..12, for parallel agent sharding:
   - Pick N at random per ticket (`$((RANDOM % 12 + 1))`) — the point is distinct tags so parallel agents can pull disjoint sets.
   - **Exception — dependency chains share a queue.** Tickets that block each other, build on each other's changes, or rewrite the same code region get the SAME queue-N, so one agent pulls the whole chain instead of colliding mid-flight. Group by dependency graph, not by topic similarity.
   - Create missing labels: `gh label create queue-<N> --color c5def5 --description "Parallel ticket shard <N> of 12"` (ignore "already exists").
5. **Write bodies** in this shape:
   - `## Summary` — what the user wants, in their words tightened up.
   - `## Details` or `## Proposal` — where it touches (file paths, existing systems to build on, design questions/constraints like determinism or the art pipeline).
   - `## How to test` — REQUIRED. Concrete steps using the project's harnesses (below). Every ticket needs this section.
6. **Create them via a script**, not one-off commands: write a temp bash script (e.g. `.create_issues.sh`) with one block per issue:

   ```bash
   gh issue create --title "..." --label "enhancement,ui" --body "$(cat <<'EOF'
   ...markdown body...
   EOF
   )"
   ```

   Run it, confirm the URLs, then `rm` the script. Bodies contain backticks and quotes — the quoted `<<'EOF'` heredoc keeps them literal.
7. **Report back** a table mapping issue number → title → queue label, plus a short note on any audit findings, cross-references between tickets, and which tickets were deliberately grouped on the same queue (and why).

## Project testing cheat-sheet (put relevant commands in each ticket's How to test)

- Session/sim tests: `cargo test -p dewdrop-core --lib [filter]` — tests live in `dewdrop-core/src/session/tests/<subsystem>.rs`, start with `use crate::session::*;`, register new files in `tests/mod.rs`.
- Client draw/recorder tests: `cargo test -p dewdrop-client --lib` — tests in `dewdrop-client/src/tests/<area>.rs`; build games with `Game::new_seeded(MAP_SEED)`.
- Manual/visual: from repo root, `cargo run -p dewdrop-client --bin dewdrop_ui -- --dump-frame N [--zoom Z --focus <kind> --seed S --out f.png]`; env var `DEWDROP_DUMP_WALK=dx,dy`.
- Video: `cargo run -p dewdrop-client --bin record_video -- --play-time N --speedup X --out evidence/videos/x.gif` (formats gif/apng/frames/mp4/webm, `--script` for timed ops).
- Determinism (sim code): use `dewdrop_core::engine::det::{HashMap, HashSet}` (build `::default()`), never std's; `cargo test -p dewdrop-core --test determinism` enforces it.
- Wasm: `cargo build -p dewdrop-web --target wasm32-unknown-unknown` — the static page is the ship target (`docs/platform.md`).
- Art: pipeline in `AGENTS.md` — `art-prompts/prompts.md` → `scripts/rd_generate.py <id>` (`--dry-run` first, `--max-usd` guard) → `scripts/rd_slice.py` → `assets/rd/` → `Art::load` fallback → verify via `dewdrop_ui --dump-frame`.

See `AGENTS.md` for the full project conventions — read it before writing tickets if anything above seems stale.
