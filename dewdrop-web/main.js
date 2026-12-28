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

  // ---- character creation -------------------------------------------------
  // The overlay's cyclers call customize() live, so the farmer standing
  // on the map behind it IS the preview. Game keys stay dead until START.
  const createEl = document.getElementById('create');
  const nameEl = document.getElementById('c-name');
  const counts = g.look_options();
  // "TITLE,opt,opt;...;KIND2,LAB,SPOT,..." -> { TITLE: [opts] }
  const tables = {};
  g.look_labels().split(';').forEach((row) => {
    const parts = row.split(',');
    tables[parts[0]] = parts.slice(1);
  });
  const slotNames = ['GENDER','SKIN','HAIR','HAIR LEN','HAIR CURL','HAT',
                     'TOP','TOP COLOR','PATTERN','BOTTOM','BOTTOM COLOR',
                     'SOCKS','SHOE STYLE','SHOE COLOR','EYES','PET','KIND','FONT'];
  // the designer's default: a girl in a dress
  const look = [0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
  let creating = true;

  // picker portraits: the same sprites the world draws, on little
  // canvases - the in-world farmer hides behind this card
  const farmerCv = document.getElementById('c-farmer');
  const petCv = document.getElementById('c-pet');
  const drawSprite = (cv, s) => {
    const w = s[0], h = s[1];
    cv.width = w;
    cv.height = h;
    const px = new Uint32Array(w * h);
    px.set(s.subarray(2, 2 + w * h));
    const img = new ImageData(new Uint8ClampedArray(px.buffer), w, h);
    cv.getContext('2d').putImageData(img, 0, 0);
  };
  const refreshPreviews = () => {
    drawSprite(farmerCv, g.farmer_sprite(new Uint32Array(look)));
    const ps = g.pet_sprite(look[15], look[16]);
    petCv.style.display = ps.length ? '' : 'none';
    if (ps.length) {
      drawSprite(petCv, ps);
      // 4x the sprite's own height: same scale as the 64px farmer
      // (16x24 -> 64x96), so a horse reads bigger than a parrot
      petCv.style.height = `${ps[1] * 4}px`;
      petCv.style.width = 'auto';
    }
  };
  const applyLook = () => {
    g.customize(nameEl.value, new Uint32Array(look));
    refreshPreviews();
  };
  const labelFor = (i) =>
    i === 16 ? (tables['KIND' + look[15]] || ['-']) : (tables[slotNames[i]] || ['?']);
  const kindRows = [];
  // the garment rows carry their own color swatches: TOP picks style on
  // the cyclers and color on the squares beside it (slot 6 -> colors in
  // slot 7, 9 -> 10, 12 -> 13); the standalone COLOR rows stay hidden
  const colorOf = { 6: 7, 9: 10, 12: 13 };
  slotNames.forEach((name, i) => {
    if (i === 7 || i === 10 || i === 13) return;
    const n = counts[i];
    const row = document.createElement('div');
    row.className = 'row';
    const lbl = document.createElement('span');
    lbl.className = 'lbl';
    lbl.textContent = name;
    const val = document.createElement('span');
    val.className = 'val';
    const show = () => {
      const t = labelFor(i);
      val.textContent = t[look[i] % t.length];
      if (i === 16) row.style.display = look[15] === 0 ? 'none' : '';
    };
    const mk = (d) => {
      const b = document.createElement('button');
      b.textContent = d < 0 ? '\u25c0' : '\u25b6';
      b.addEventListener('click', () => {
        look[i] = (look[i] + d + n) % n;
        kindRows.forEach((k) => k());
        show();
        applyLook();
      });
      return b;
    };
    row.appendChild(lbl);
    row.appendChild(mk(-1));
    row.appendChild(val);
    row.appendChild(mk(1));
    if (colorOf[i] !== undefined) {
      const cs = colorOf[i];
      const pal = g.palette(cs);
      const wrap = document.createElement('div');
      wrap.className = 'swatches';
      for (let c = 0; c < pal.length / 3; c++) {
        const b = document.createElement('button');
        b.className = 'sw' + (look[cs] === c ? ' on' : '');
        b.style.background = `rgb(${pal[c * 3]},${pal[c * 3 + 1]},${pal[c * 3 + 2]})`;
        b.addEventListener('click', () => {
          look[cs] = c;
          wrap.querySelectorAll('.sw').forEach((s, j) =>
            s.classList.toggle('on', j === c));
          applyLook();
        });
        wrap.appendChild(b);
      }
      row.appendChild(wrap);
    }
    document.getElementById('c-rows').appendChild(row);
    if (i === 16) kindRows.push(show);
    show();
  });
  nameEl.addEventListener('input', applyLook);
  nameEl.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') document.getElementById('start').click();
    e.stopPropagation(); // typing shouldn't walk the farmer
  });
  // zoom in on the farmer so the picks read as a real preview
  g.set_zoom(3.5);
  g.center_player();
  applyLook();
  document.getElementById('start').addEventListener('click', () => {
    applyLook();
    creating = false;
    createEl.style.display = 'none';
    g.set_zoom(2.0);
  });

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

  // ---- the action pad ---------------------------------------------------
  // TALK/GIVE/USE/BUY/ITEM are taps; RUN is hold-to-sprint like Shift.
  const press = (id, fn) => {
    const el = document.getElementById(id);
    el.addEventListener('pointerdown', (e) => { e.preventDefault(); fn(); });
  };
  press('b-talk', () => g.talk());
  press('b-give', () => g.give());
  press('b-use', () => g.interact());
  press('b-buy', () => g.buy());
  press('b-sell', () => g.sell());
  press('b-item', () => g.cycle_item());
  press('b-pause', () => g.toggle_pause());
  press('b-ride', () => g.ride());
  const runBtn = document.getElementById('b-run');
  runBtn.addEventListener('pointerdown', (e) => {
    e.preventDefault(); runBtn.classList.add('held'); g.run(true);
  });
  const runOff = () => { runBtn.classList.remove('held'); g.run(false); };
  runBtn.addEventListener('pointerup', runOff);
  runBtn.addEventListener('pointercancel', runOff);
  runBtn.addEventListener('pointerleave', runOff);

  // ---- keyboard ---------------------------------------------------------
  // WASD/arrows steer like a held drag; Shift sprints; E/F/G/B/Q act;
  // 1/2/3 answer scenes; P pauses.
  const pressed = new Set();
  const dirs = {
    w: [0, -1], arrowup: [0, -1], s: [0, 1], arrowdown: [0, 1],
    a: [-1, 0], arrowleft: [-1, 0], d: [1, 0], arrowright: [1, 0],
  };
  const rewalk = () => {
    let dx = 0, dy = 0;
    for (const k of pressed) {
      const v = dirs[k];
      if (v) { dx += v[0]; dy += v[1]; }
    }
    const len = Math.hypot(dx, dy) || 1;
    g.steer(dx / len, dy / len);
  };
  window.addEventListener('keydown', (e) => {
    if (creating) return;
    const k = e.key.toLowerCase();
    if (dirs[k]) {
      if (!e.repeat) { pressed.add(k); rewalk(); }
      e.preventDefault();
      return;
    }
    if (e.repeat) return;
    if (k === 'shift') { g.run(true); runBtn.classList.add('held'); }
    else if (k === 'e') g.talk();
    else if (k === 'f') g.interact();
    else if (k === 'g') g.give();
    else if (k === 'b') g.buy();
    else if (k === 's') g.sell();
    else if (k === 'q') g.cycle_item();
    else if (k === 'r') g.ride();
    else if (k === 'p') g.toggle_pause();
    else if (k === '1') g.choose(0);
    else if (k === '2') g.choose(1);
    else if (k === '3') g.choose(2);
  });
  window.addEventListener('keyup', (e) => {
    const k = e.key.toLowerCase();
    if (dirs[k]) { pressed.delete(k); rewalk(); }
    else if (k === 'shift') { g.run(false); runBtn.classList.remove('held'); }
  });
  // losing focus mid-walk would leave the farmer running forever
  window.addEventListener('blur', () => {
    pressed.clear(); g.steer(0, 0); g.run(false); runBtn.classList.remove('held');
  });

  // ---- the loop ---------------------------------------------------------
  const hud = document.getElementById('hud');
  const choiceEl = document.getElementById('choice');
  let lastDay = 0, lastHud = '', lastChoice = '';
  const frame = () => {
    g.tick();
    if (g.frame_len()) {
      const px = new Uint8ClampedArray(wasm.memory.buffer, g.frame_ptr(), g.frame_len());
      ctx.putImageData(new ImageData(px, canvas.width, canvas.height), 0, 0);
    }
    const d = g.day();
    if (d !== lastDay) { lastDay = d; dayEl.textContent = `Day ${d}`; }
    const h = `${g.holding() || 'empty hands'}\n${g.gold()}g  \u26a1${g.energy()}`;
    if (h !== lastHud) { lastHud = h; hud.textContent = h; }
    // a pending scene becomes tappable answer buttons
    const pc = g.pending_choice();
    if (pc !== lastChoice) {
      lastChoice = pc;
      choiceEl.className = pc ? 'on' : '';
      choiceEl.innerHTML = '';
      if (pc) {
        const [prompt, ...opts] = pc.split('|');
        const p = document.createElement('div');
        p.className = 'prompt';
        p.textContent = prompt;
        choiceEl.appendChild(p);
        opts.forEach((o, i) => {
          const b = document.createElement('button');
          b.textContent = o;
          b.addEventListener('pointerdown', (e) => { e.preventDefault(); g.choose(i); });
          choiceEl.appendChild(b);
        });
      }
    }
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
}

start().catch((e) => { boot.textContent = `couldn't wake the village: ${e}`; });
