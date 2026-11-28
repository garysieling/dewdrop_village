# AGENTS.md - Dewdrop Village Project Instructions

Dewdrop Village is a farming/life-sim game (Stardew Valley-like) designed by a
child - the design is hand-written and photographed into `design/` (see
`design/INDEX.md` and `design/npcs.md`). Her pages are the spec: when design
pages and code disagree, the pages win or the question goes to her via
`design/QUESTIONS.md` (route through Gary - questions must stay kid-readable).
The designer answers on paper scans: any designer-facing question doc also
gets a printable PDF (`python scripts/md_to_pdf.py design/QUESTIONS.md`)
committed next to it and linked on the ticket - she can't read a markdown
file. Do this for every ticket that produces questions for her.

Ported from `garysieling/game2`'s conventions - that repo is the sibling
checkout at `F:\projects\game2` and remains the reference implementation.

## Ticket Loop
- When asked to take/work a ticket or issue: follow `.claude/skills/ticket-loop/SKILL.md`
  (claim a `grilled` or `agent-ready` issue, plan + test plan, branch, verify
  with the repo's dump-frame/bench/test tooling, self-review the diff, merge,
  then next). `in-progress` means claimed.
- Grilling is a separate pass: `.claude/skills/grill/SKILL.md` ("grill me about
  open tickets") asks the hard questions per open issue, records answers as an
  issue comment, and tags the issue `grilled`. Only `grilled`/`agent-ready`
  issues are safe to take - except actionable bug reports (crash traces, clear
  repros, plainly broken behavior), which skip grilling.
- Design questions that only the designer can answer go in
  `design/QUESTIONS.md`, not in issue comments - Gary relays them.
- EVERY PR carries visual evidence in its body: a screenshot minimum, a
  `record_video` GIF when the change moves. Commit the files under
  `evidence/` on the PR branch and embed them with `?raw=true` blob links
  so they render inline (see the ticket-loop skill's PR stage).
- PUSH after every commit - Gary asked that no work sits unpushed.
- Research tickets are labeled `research` and run the survey workflow
  (`.claude/skills/literature-survey/SKILL.md`): survey the domain, cite
  sources, write findings to `wiki/`. A research ticket is **not done until it
  has produced proposal tickets** - each credible mechanic/content find gets
  filed as its own `enhancement` issue referencing the research ticket.

## Layout
- Read `docs/architecture.md` before adding code: sim vs public views
  (`UiModel`, `AgentObs`) vs probe (omniscient, tests only) vs the client (the
  `dewdrop-client` crate: draws a `UiModel`, owns the window + art, and depends
  on `dewdrop-core`, never the reverse). `dewdrop-web` is the wasm shell beside
  the client for the static-page build (`docs/platform.md`).
- The sim is deterministic per seed: use `dewdrop_core::engine::det::{HashMap,
  HashSet}` (build with `::default()`), never std's randomly-seeded ones, no
  wall-clock or OS randomness, and don't let iteration order depend on anything
  but the seed. `cargo test -p dewdrop-core --test determinism` enforces it.
- Sim unit tests live in `dewdrop-core/src/session/tests/<subsystem>.rs`
  (start with `use crate::session::*;`; add new files to `tests/mod.rs`).
- Tests that draw live in `dewdrop-client/src/tests/` and see only `session`'s
  public API; run them with `cargo test -p dewdrop-client --lib`.

## Build & Test Instructions

### Windows GNU Toolchain Note
On Windows with `x86_64-pc-windows-gnu`, crates generating Windows import
libraries (`getrandom` under `rand`) need `dlltool.exe`. If missing:
```bash
PATH="$PATH:$USERPROFILE/.rustup/toolchains/stable-x86_64-pc-windows-gnu/lib/rustlib/x86_64-pc-windows-gnu/bin/self-contained"
```

### Running Tests & Tools
```bash
cargo test --workspace                      # everything
cargo test -p dewdrop-core --lib            # sim tests
cargo test -p dewdrop-client --lib          # draw/record tests
cargo run -p dewdrop-client --bin dewdrop_ui -- --dump-frame 120 --seed 1 --zoom 2 --focus player --out frame.png
```
Run bins from the repo root so `assets/` resolves. Dump env vars:
`DEWDROP_DUMP_WALK=dx,dy` holds a walk for the dumped frames.

### Video capture
```bash
cargo run -p dewdrop-client --bin record_video -- --play-time 20 --speedup 4 --out evidence/videos/farm.gif
```
Formats: gif (default), apng, frames (PNG seq), mp4/webm (needs ffmpeg on PATH
or `--ffmpeg-path`). `--script file.txt` drives the player with timed ops
(`walk`/`stop`/`click`/`look`/`pause`) - see `dewdrop-client/src/record.rs`.

### GitHub Pages
Every push to `main` rebuilds `dewdrop-web` and deploys it to
https://garysieling.github.io/dewdrop_village/ via
`.github/workflows/pages.yml` (wasm32 build + wasm-bindgen-cli matching
Cargo.lock's wasm-bindgen version + `actions/deploy-pages`). The site is
self-contained: all art is `include_bytes!`-embedded in the wasm on that
target, so `assets/rd/` is never fetched. `?seed=N` picks the world seed.

## Art Pipeline (Retro Diffusion)
- Recipe adapted from game2 (`F:\projects\game2\assets\rd\README.md`): prompts
  cataloged in `art-prompts/prompts.json` -> `scripts/rd_generate.py <id>`
  (`--dry-run` first; `--max-usd` guard) -> raw sheets in `art-prompts/raw/<id>/`
  (receipts, re-slicable) -> `scripts/rd_slice.py` -> `assets/rd/<name>.png` ->
  `Art::load` picks it up, procedural placeholder otherwise.
- API token: `$RETRODIFFUSION_API_KEY` or `~/.config/retrodiffusion/token`.
  Never commit it. `art-prompts/generated.json` is the tracked spend ledger.
- Carry-over lessons: `four_angle_walking` needs 48px and draws only people;
  describe appearance positively (negatives backfire); ask 256px sheets and
  box-resample to a target height (`name@H`); `rd_pro__inventory_items` 7x7
  sheets are the best value.

## Conventions for tickets
File issues per `.devin/skills/tickets/SKILL.md`: ground in real paths, one
`queue-N` shard label (dependency chains share a shard), `## Summary` /
`## Details` / `## How to test` sections with concrete repo commands.
