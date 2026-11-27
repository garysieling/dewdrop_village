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
- Prompt describes the SUBJECT only; prompt_style carries the pixel look.
- Describe appearance positively — "no helmet"-style negatives backfire.
- Sync API calls must NOT send an Idempotency-Key header.
- Budget: `--max-usd` guard defaults to $2 per invocation.

## Status

First batch (player + twins walks, farmhouse) is queued in prompts.json,
~$0.33, dry-run clean — blocked on an account top-up (balance was $0.01).
