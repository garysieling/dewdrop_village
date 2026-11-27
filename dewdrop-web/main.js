// dewdrop-web's JS side: boot the wasm, blit each rendered frame to the
// canvas, and turn pointer input into the sim's commands.
//
// Touch controls (docs/platform.md):
//   tap          -> tap-to-move (sim ClickMap through the camera)
//   drag         -> steer the player while held (a cheap joystick)
//   pinch        -> zoom
// The sim's own click path resolves taps the same way the window does.

import init, { WasmGame } from './pkg/dewdrop_web.js';

const canvas = document.getElementById('screen');
const ctx = canvas.getContext('2d');
const boot = document.getElementById('boot');
const dayEl = document.getElementById('day');

async function start() {
  const wasm = await init();
  const seed = parseInt(new URLSearchParams(location.search).get('seed') || '1', 10);
  const g = new WasmGame(seed);
  g.render();
  canvas.width = g.frame_width();
  canvas.height = g.frame_height();
  boot.style.display = 'none';

  // ---- input ------------------------------------------------------------
  // pointer position -> canvas pixels (the canvas is CSS-scaled)
  const toCanvas = (e) => {
    const r = canvas.getBoundingClientRect();
    return [
      (e.clientX - r.left) * (canvas.width / r.width),
      (e.clientY - r.top) * (canvas.height / r.height),
    ];
  };

  let downAt = null;      // [x, y, time] where the pointer landed
  let dragging = false;   // held and steering
  let pinch = null;       // two-pointer distance at pinch start

  canvas.addEventListener('pointerdown', (e) => {
    canvas.setPointerCapture(e.pointerId);
    downAt = [...toCanvas(e), performance.now()];
    dragging = false;
  });

  canvas.addEventListener('pointermove', (e) => {
    if (e.pointerType === 'touch' && pinch !== null) return;
    if (!downAt) return;
    const [x, y] = toCanvas(e);
    const dx = x - downAt[0], dy = y - downAt[1];
    // a short press is a tap; a longer drag steers
    if (!dragging && (dx * dx + dy * dy) > 24 * 24) dragging = true;
    if (dragging) {
      const len = Math.hypot(dx, dy) || 1;
      g.steer(dx / len, dy / len);
    }
  });

  const release = (e) => {
    if (!downAt) return;
    const [x, y] = toCanvas(e);
    const held = performance.now() - downAt[2];
    if (dragging) {
      g.steer(0, 0);            // lift the steer
    } else if (held < 400) {
      g.tap(x, y);              // a tap: walk there
    }
    downAt = null;
    dragging = false;
  };
  canvas.addEventListener('pointerup', release);
  canvas.addEventListener('pointercancel', release);

  // pinch zoom: two pointers, distance ratio -> set_zoom
  const active = new Map();
  canvas.addEventListener('pointerdown', (e) => {
    active.set(e.pointerId, e);
    if (active.size === 2) {
      const [a, b] = [...active.values()];
      pinch = Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
    }
  });
  canvas.addEventListener('pointermove', (e) => {
    if (!active.has(e.pointerId)) return;
    active.set(e.pointerId, e);
    if (pinch !== null && active.size === 2) {
      const [a, b] = [...active.values()];
      const d = Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
      if (d > 10) {
        g.set_zoom(2.0 * (d / pinch));
        pinch = d;
      }
    }
  });
  const lift = (e) => { active.delete(e.pointerId); if (active.size < 2) pinch = null; };
  canvas.addEventListener('pointerup', lift);
  canvas.addEventListener('pointercancel', lift);

  // ---- the loop ---------------------------------------------------------
  let lastDay = 0;
  const frame = () => {
    g.tick();
    if (g.frame_len()) {
      const px = new Uint8ClampedArray(wasm.memory.buffer, g.frame_ptr(), g.frame_len());
      ctx.putImageData(new ImageData(px, canvas.width, canvas.height), 0, 0);
    }
    const d = g.day();
    if (d !== lastDay) { lastDay = d; dayEl.textContent = `Day ${d}`; }
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
}

start().catch((e) => { boot.textContent = `couldn't wake the village: ${e}`; });
