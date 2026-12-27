# Architecture

Dewdrop Village uses the same layering game2 proved out. **When you add code,
put it in the layer it belongs to.**

```
             +-------------------------------------------------+
  test /     |  probe (omniscient): ProbeView, secret state,   |  tests, scripted
  harness    |  scenario setups                                 |  playtests, bots
             +-------------------------------------------------+
                              | reads everything
             +-------------------------------------------------+
  sim        |  Game: map, player, villagers, day/frame loop,   |  authoritative,
  (local)    |  friendship, items. No art, no camera, no window. |  deterministic
             |                                                  |  per seed
                 | ui_model()             | agent_obs()
                 v                        v
             +----------------+    +----------------+
  public     |  UiModel       |    |  AgentObs      |   what a player / an
  views      |  (model.rs)    |    |  (later)       |   AI agent may know.
             +----------------+    +----------------+   Serializable.
                 |  ^ Command                |  ^ AgentCmd
                 v  |                        v  |
             +----------------+    +----------------+
  clients    |  dewdrop-client|    |  agent bots,   |
             |  dewdrop-web   |    |  playtesters   |
             +----------------+    +----------------+
```

Rules:

1. **The sim never draws.** `Game` owns no sprites, camera or window state.
2. **Clients only read their public view.** `View::render` takes a `UiModel`,
   never a `Game`. This is what lets the same frame be drawn by the desktop
   window, a `--dump-frame`, the recorder, or the wasm page - and keeps
   players and AIs non-omniscient.
3. **Only tests and harnesses use the probe.** `session::probe` exposes the
   hidden truth for scenario tests and graders. Nothing in `model.rs` or the
   client may depend on it.
4. **Deterministic per seed.** `dewdrop-core` uses
   `engine::det::{HashMap, HashSet}` (fixed-key hasher) instead of std's
   random-seeded collections, an xorshift RNG seeded at world gen, and no
   wall-clock reads. `cargo test -p dewdrop-core --test determinism` replays
   two runs of the same seed and compares `Game::state_digest()`.
5. **Perf telemetry is separate.** A bench mode measures update/model/render
   ms and must cost nothing when off.

## Where code lives

| Area | Path | Notes |
|------|------|-------|
| Sim state & frame loop | `dewdrop-core/src/session.rs` | `Game`, `Command`, `update`, `ui_model`, `state_digest` |
| World map | `dewdrop-core/src/session/map.rs` | tiles, structures, collision, exits |
| World generation | `dewdrop-core/src/session/setup.rs` | `Game::new_seeded` - the Map 1 farm |
| Public view | `dewdrop-core/src/session/model.rs` | `UiModel` + its types |
| Omniscient | `dewdrop-core/src/session/probe.rs` | `ProbeView` for tests |
| Sim unit tests | `dewdrop-core/src/session/tests/` | one file per subsystem |
| Determinism guard | `dewdrop-core/tests/determinism.rs` | two-run replay comparison |
| Render | `dewdrop-client/src/` | `View`, `Art`, draw helpers - public API only |
| Recorder | `dewdrop-client/src/record.rs` | gif/apng/frames/ffmpeg sinks + script ops |
| Bins | `dewdrop-client/src/bin/` | `dewdrop_ui` (window + dumps), `record_video` |
| Draw tests | `dewdrop-client/src/tests/` | `Game::new_seeded(MAP_SEED)` + render asserts |
| Wasm shell | `dewdrop-web/` | cdylib + `index.html`/`main.js`; see `docs/platform.md` |

The client is its own crate so the compiler enforces rules 1 and 2; probe use
is enforced by review and tests.

## Input parity

Every player-facing `Command` is reachable on all three clients. Context
verbs ride on `Interact`/`Talk`/`Give`/`Buy`/`Sell`/`Choice` - farming,
pet care, shops, the barn, and scenes add no new command surface.

| Command | `dewdrop_ui` | `record_video` script | wasm (`dewdrop-web`) |
|---------|--------------|----------------------|----------------------|
| Walk / MoveTo / ClickMap | WASD + click | `walk`/`moveto`/`click` | `steer`/`tap` |
| CancelApproach | `Esc` | `cancel` | re-tap / steer |
| Talk / Interact / Give | `E` / `F` / `G` | `talk`/`use`/`give` | TALK/GIVE/USE buttons + `e`/`f`/`g` |
| CycleItem / Buy / Sell | `Q` / `B` / `S` | `cycle`/`buy`/`sell` | ITEM/BUY/SELL buttons + `q`/`b`/`s` |
| Run / TogglePause | `Shift` / `P` | `run`/`walk_on`/`pause` | RUN hold + PAUSE button, `shift`/`p` |
| Choice | `1`/`2`/`3` | `choice N` | choice box buttons + `1`/`2`/`3` |
| Customize | start picker | `DEWDROP_LOOK` env | create screen |
| SetWeather | `--weather` flag | `weather` op | - (debug only) |
