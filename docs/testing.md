# Testing strategy

Adapted from game2's harnesses (`F:\projects\game2\AGENTS.md`,
`docs/architecture.md`). Two layers: generic engine harnesses, and the part
unique to this game - **each design page in `design/INDEX.md` is a spec, and
gets scenario tests.**

## Engine harnesses

| Harness | What | Command / where |
|---------|------|-----------------|
| Sim unit tests | per-subsystem files, `dewdrop-core/src/session/tests/<name>.rs` | `cargo test -p dewdrop-core --lib` |
| Determinism | same seed, two runs, compare `Game::state_digest()` | `cargo test -p dewdrop-core --test determinism` |
| Layering | sim never draws (`dewdrop-core` must not depend on `dewdrop-client`); client sees only `UiModel` | crate split enforces it; a review rule |
| Draw tests | render a `UiModel`, assert on pixels/structure | `cargo test -p dewdrop-client --lib` (`src/tests/`) |
| Dump-frames | headless screenshot for eyeball review | `dewdrop_ui --dump-frame N [--zoom Z --focus K --seed S --out f.png]`; env `DEWDROP_DUMP_WALK=dx,dy` |
| Video capture | headless play-through -> gif/apng/frames/mp4 | `record_video --play-time 20 --speedup 4 --out evidence/videos/x.gif`; `--script` drives timed ops |
| Bench | update/model/render p50/p95, free when off | `DEWDROP_BENCH=N dewdrop_ui --dump-frame T` (planned; add `timed!` sections as sim grows) |
| Wasm smoke | the page builds and renders | `cargo build -p dewdrop-web --target wasm32-unknown-unknown` |

## Design-page scenario tests (the real spec)

Each mechanic from the design pages gets a test as it lands:

- **Friendship stars** (page: friendship-stars) - talk/gift raises stars;
  thresholds: 3 = enter their room, 5 = may start dating, N = marriage
  (10 vs 15 unresolved - `design/QUESTIONS.md`).
- **The flower ask** (dating) - needs Haveir's flowers + single + 5 stars;
  rejection costs 1 star; acceptance flips status Single -> Dating and the
  partner blushes.
- **Jealousy scene** - gifting another single while dating triggers the
  3-option scene; the wrong answer ("we hang out a lot!") breaks up.
- **Wilted flowers** - flowers + furnace -> wilted flowers (brown/black
  item) -> giving them ends a relationship.
- **Yara / mermaid ring** - she appears only on a rainy day on the second
  beach; the ring is a proposal item gated on max stars; proposal -> wedding
  next morning at wake-up -> spouse moves in.
- **Double bed** - spouse refuses talk/kiss the day after the wedding if it
  wasn't bought from Rin.
- **Kisses** - the first two spouse kisses restore energy.
- **Economy** - start with 2,000 gold; sell goods for money; notice-board
  requests pay out; pay Mary for farm supplies.
- **Kids** - Austin (8) and Vivian (8) can earn friendship stars but can
  never be dated.

## Long-run graders (when the sim grows)

- **Scripted romance playthrough** - a bot walks the whole arc: daily talk +
  gifts -> Haveir's 1-star note -> flower ask at 5 -> jealousy scene (right
  answer) -> max stars -> rainy-day ring -> double bed -> wedding -> spouse
  moved in. THE regression for the social game.
- **Farm economy loop** - plant -> water -> harvest -> sell -> buy seeds;
  assert gold grows and the loop never dead-ends.
- **Kid-acceptance pass** - dump-frames reviewed against the design pages
  side by side (does the coop really have two doors?).

## Conventions

- New sim work gets a `timed!`-style section so bench output shows it.
- Tests that teleport entities must also fix their plan/goal, or they'll
  walk back (learned the hard way in game2's routines).
