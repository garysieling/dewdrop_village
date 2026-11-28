# Art pipeline (Retro Diffusion)

Short version of game2's recipe, adapted for dewdrop (top-down, not isometric).

## Flow

1. Entries live in `art-prompts/prompts.json` (hand-maintained manifest —
   there's no generator script here; the file IS the manifest).
2. `python scripts/rd_generate.py <id-filter> --dry-run` — free, prices the
   batch server-side and prints the account balance.
3. `python scripts/rd_generate.py <id-filter>` — spends money. Writes
   `art-prompts/raw/<id>/<n>.png` + `meta.json`; records the id in
   `art-prompts/generated.json` (tracked: the ledger of PAID work).
4. `python scripts/rd_slice.py art-prompts/raw/<id>/0.png --preview out.png`
   then re-run with `r0c0=name` exports into `assets/rd/`.
5. Wire into `Art::load` in `dewdrop-client/src/art.rs` — keep the
   procedural fallback so missing files degrade, not crash.
6. Verify: `cargo run -p dewdrop-client --bin dewdrop_ui -- --dump-frame 200 --focus house`.

## Token

`$RETRODIFFUSION_API_KEY`, else `~/.config/retrodiffusion/token`.
Never commit it. `art-prompts/raw/` is gitignored (paid output is large).

## Learned so far

- Dewdrop is TOP-DOWN: use `rd_animation__four_angle_walking` (48px — 32
  fails), `rd_tile__tile_object`, `rd_mini__topdown_item`,
  `rd_pro__default`. Never `ISO_*` / `rd_pro__isometric` (game2's set).
- `rd_pro__topdown` does NOT reliably remove backgrounds (opaque tan/gray
  backdrops leak through `remove_bg`) — `rd_mini__topdown_item` is the
  dependable transparent-sprite style for items/animals.
- `--force` re-runs land in timestamped sibling dirs
  (`raw/<id>-<timestamp>/`), NOT over `raw/<id>/` — slicers must prefer
  the newest sibling (see `rd_pet_slice.py::dir_candidates`).
- Prompt describes the SUBJECT only; prompt_style carries the pixel look.
- Describe appearance positively — "no helmet"-style negatives backfire.
- Sync API calls must NOT send an Idempotency-Key header.
- Budget: `--max-usd` guard defaults to $2 per invocation.

## Status

Third batch: all 16 pets (`pet-<parrot|dog|cat|horse>-<0..3>.png`,
breed variants per `PET_KINDS`) sliced by `scripts/rd_pet_slice.py`
(crops alpha, fits per-species heights 14-24px); 3 hat overlays
(`hat-straw/cap/beanie.png`) composited onto `figure()` by `Art::figure`;
and walk strips for the 9 villagers who had none (`nora`, `jackson`,
`carlee`, `josh`, `adrian`, `nina`, `austin`, `vivian`, `yara` —
`npcs.rs` `strip` fields now point at them, so every NPC has RD art).

Second batch landed: every ground tile (`tile-<name>-<0..3>.png`, 16x16,
cycled per tile by `tile_jitter`) and every structure sprite
(coop/village_house/shop/furniture buildings + well/tree/rock/fence/
pet_bowl/seed_box/bush/notice_board/bed props). `Art::tiles` holds the
ground variants; `view.rs` blits them and falls back to the flat
`ground_rgb` colours per-ground when a slot is empty. The wasm page
has no filesystem, so `art.rs` embeds every file via `include_bytes!`
(`EMBEDDED` table - regenerate it when adding assets) and native still
reads `assets/rd/` live.

First batch: `player-walk.png` (16-frame 4-dir strip, wired into
`Art::player_frame`), `marigold-walk.png` + `cleo-walk.png` (exported,
unwired until NPCs exist), `house.png` (wired). The account is a
subscription — the `balance` field reads ~$0 but generations run free.

Gotchas learned: `rd_animation__four_angle_walking` order is
**up, left, down, right** (verified against dumps); walk strips come out
as animated gifs — `scripts/rd_walk_strip.py <gif> <out.png>` crops each
frame to its figure, resizes to --height, and lays out uniform cells
feet-anchored bottom-center. **Cells must be `--height 30 --cell-w 24`**:
`WALK_CELL_W` in art.rs is 24, and a narrower strip slices into fewer
than 16 cells, which silently falls back to the palette placeholder.
