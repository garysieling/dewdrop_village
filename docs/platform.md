# Platform decision: static WASM page first

Decision (2026-11-27): the primary ship target is a **static web page** -
open a URL on a phone, play. No app store, no install, no backend. Prior art:
`F:\projects\game2\game2-web` does exactly this (cdylib wasm-bindgen crate +
`index.html` full-viewport canvas, `image-rendering: pixelated`).

## Stack

- Rust -> `wasm32-unknown-unknown`, `wasm-bindgen` cdylib (`dewdrop-web`).
- The same `dewdrop-core` sim runs *in the page*; `dewdrop-client`'s
  `View::render` produces an RGBA `Buffer` that JS blits to a `<canvas>`.
  The desktop window (`minifb`) is the dev tool, not the product.
- Serving: any static host (GitHub Pages is the zero-effort default):
  `index.html` + `dewdrop_web_bg.wasm` + `main.js` + `assets/`.
- No server, no accounts, no multiplayer for v1. Save = `localStorage` later.

## Touch controls

- **Tap on the map = walk there** (tap-to-move; blocked tiles stop the walk).
- **Tap on a thing/person = walk over and interact** when interaction lands.
- **Tap-and-hold / drag = steer** the player continuously (the cheap
  joystick substitute).
- Buttons the design needs (talk, gift, inventory) become HTML `<button>`
  overlays like game2-web's sound gear - DOM UI, not canvas, so they get
  phone-sized hit areas for free.
- Readable at ~360px wide: pixel art renders at integer scale; pick the
  scale from `window.devicePixelRatio`/`innerWidth` at boot.

## Budgets

- Total page weight (wasm + JS + art) target **< 20 MB** so it loads on a
  phone connection; the sim core should stay < ~3 MB gzipped.
- First paint must not block on assets it doesn't need (boot text shows
  immediately, like game2-web's "the village is waking…").

## Browser targets

Mobile Safari (iOS) and Chrome (Android) - the two that matter on phones.
Desktop browsers get the same page for free.

## Build

```bash
rustup target add wasm32-unknown-unknown
# one-command build (documented in dewdrop-web/README once wired):
cargo build -p dewdrop-web --target wasm32-unknown-unknown --release
# then wasm-bindgen-cli or wasm-pack emits the JS glue into dist/
```
