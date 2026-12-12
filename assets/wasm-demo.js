// In-browser WebAssembly demo box on an emulator's landing page.
// Drives any emuforge forge-wasm core (interface 0.1) via emuforge_hello with zero hardcoded
// per-console tables. Loads the .wasm binary lazily only when the visitor opens or drops a file.
//
// All text is set via textContent or DOM nodes, never innerHTML, and .wasm fetches are restricted
// to same-origin /wasm/<id>/<id>.wasm paths.
'use strict';
(() => {
  const WASM_URL = /^\/wasm\/[a-z][a-z0-9]{1,30}\/[a-z][a-z0-9]{1,30}\.wasm$/;
  const INTERFACE = 1;

  // Canonical bit positions shared between keyboard and gamepad input.
  const PAD_TO_CANON = {
    south: 0,
    east: 1,
    west: 2,
    north: 3,
    l1: 4,
    r1: 5,
    l2: 6,
    r2: 7,
    select: 8,
    start: 9,
    up: 10,
    down: 11,
    left: 12,
    right: 13,
  };

  const KEY_TO_CANON = {
    KeyZ: 0,
    KeyX: 1,
    KeyA: 2,
    KeyS: 3,
    KeyQ: 4,
    KeyE: 5,
    Digit1: 6,
    Digit2: 7,
    ShiftLeft: 8,
    ShiftRight: 8,
    Backspace: 8,
    Enter: 9,
    ArrowUp: 10,
    ArrowDown: 11,
    ArrowLeft: 12,
    ArrowRight: 13,
  };

  const PAD_LEGEND_KEY = {
    south: 'Z',
    east: 'X',
    west: 'A',
    north: 'S',
    l1: 'Q',
    r1: 'E',
    l2: '1',
    r2: '2',
    start: 'Enter',
    select: 'Shift',
  };

  const PAD_BUTTON_INDEX = {
    south: 0,
    east: 1,
    west: 2,
    north: 3,
    l1: 4,
    r1: 5,
    l2: 6,
    r2: 7,
    select: 8,
    start: 9,
    l3: 10,
    r3: 11,
    up: 12,
    down: 13,
    left: 14,
    right: 15,
  };

  const safeWasmUrl = (url) => (typeof url === 'string' && WASM_URL.test(url) ? url : null);

  const formatBytes = (bytes) => {
    if (!Number.isFinite(bytes) || bytes <= 0) return '—';
    if (bytes >= 1024 * 1024) return `${(bytes / 1048576).toFixed(2)} MiB`;
    return `${Math.round(bytes / 1024)} KiB`;
  };

  // Builds canonical->core button pairs and a compact keyboard legend from core.hello.buttons.
  const buildKeyBindings = (buttons) => {
    const defs = Array.isArray(buttons) ? buttons : [];
    const pairs = [];
    const legend = [];
    let hasDpad = false;
    const seenPad = new Set();

    for (let i = 0; i < defs.length && i < 32; i++) {
      const btn = defs[i];
      if (!btn || typeof btn.pad !== 'string') continue;
      const canon = PAD_TO_CANON[btn.pad];
      if (canon !== undefined) {
        pairs.push([1 << canon, 1 << i]);
      }
      if (btn.pad === 'up' || btn.pad === 'down' || btn.pad === 'left' || btn.pad === 'right') {
        hasDpad = true;
      }
    }

    if (hasDpad) {
      legend.push({keys: ['←', '↑', '↓', '→'], label: 'D-Pad'});
    }

    for (const pad of ['south', 'east', 'west', 'north', 'l1', 'r1', 'l2', 'r2', 'start', 'select']) {
      if (seenPad.has(pad)) continue;
      const match = defs.find((b) => b && b.pad === pad);
      if (match) {
        seenPad.add(pad);
        legend.push({keys: [PAD_LEGEND_KEY[pad]], label: String(match.name || pad)});
      }
    }

    return {pairs, legend};
  };

  const remapCanon = (canonMask, pairs) => {
    let out = 0;
    for (let i = 0; i < pairs.length; i++) {
      if (canonMask & pairs[i][0]) out |= pairs[i][1];
    }
    return out >>> 0;
  };

  const buttonPressed = (buttons, idx) => {
    const b = buttons && buttons[idx];
    return !!(b && (b.pressed || b.value > 0.5));
  };

  const axisToI16 = (v) => {
    if (!Number.isFinite(v)) return 0;
    const clamped = Math.max(-1, Math.min(1, v));
    return (Math.sign(clamped) * Math.round(Math.abs(clamped) * 32767)) | 0;
  };

  // Maps all connected W3C gamepads directly onto the core's button bitmask and 4 analog axes.
  const mapGamepads = (rawPads, buttons) => {
    const defs = Array.isArray(buttons) ? buttons : [];
    const hasL2 = defs.some((b) => b && b.pad === 'l2');
    const hasR2 = defs.some((b) => b && b.pad === 'r2');
    const deadzone = 0.4;
    let mask = 0;
    let name = '';
    const axes = [0, 0, 0, 0];

    if (rawPads) {
      for (let p = 0; p < rawPads.length; p++) {
        const gp = rawPads[p];
        if (!gp || gp.connected === false) continue;
        if (!name) name = String(gp.id || `Gamepad ${p + 1}`);
        const b = gp.buttons || [];
        const ax = gp.axes || [];

        let up =
          buttonPressed(b, 12) ||
          (ax[1] !== undefined && ax[1] < -deadzone) ||
          (ax[7] !== undefined && ax[7] < -deadzone);
        let down =
          buttonPressed(b, 13) ||
          (ax[1] !== undefined && ax[1] > deadzone) ||
          (ax[7] !== undefined && ax[7] > deadzone);
        let left =
          buttonPressed(b, 14) ||
          (ax[0] !== undefined && ax[0] < -deadzone) ||
          (ax[6] !== undefined && ax[6] < -deadzone);
        let right =
          buttonPressed(b, 15) ||
          (ax[0] !== undefined && ax[0] > deadzone) ||
          (ax[6] !== undefined && ax[6] > deadzone);

        if (gp.mapping !== 'standard' && ax.length > 9 && ax[9] >= -1.05 && ax[9] <= 1.05) {
          const pov = ax[9];
          if (pov < -0.6 || pov > 0.85) up = true;
          if (pov > -0.25 && pov < 0.55) down = true;
          if (pov > 0.3 && pov <= 1.05) left = true;
          if (pov > -0.85 && pov < -0.05) right = true;
        }

        for (let i = 0; i < defs.length && i < 32; i++) {
          const pad = defs[i] && defs[i].pad;
          if (!pad) continue;
          let hit = false;
          if (pad === 'up') hit = up;
          else if (pad === 'down') hit = down;
          else if (pad === 'left') hit = left;
          else if (pad === 'right') hit = right;
          else if (pad === 'l1') hit = buttonPressed(b, 4) || (!hasL2 && buttonPressed(b, 6));
          else if (pad === 'r1') hit = buttonPressed(b, 5) || (!hasR2 && buttonPressed(b, 7));
          else if (pad in PAD_BUTTON_INDEX) hit = buttonPressed(b, PAD_BUTTON_INDEX[pad]);
          if (hit) mask |= 1 << i;
        }

        if (ax.length >= 2) {
          const lx = axisToI16(ax[0]);
          const ly = axisToI16(-ax[1]);
          if (Math.abs(lx) > Math.abs(axes[0])) axes[0] = lx;
          if (Math.abs(ly) > Math.abs(axes[1])) axes[1] = ly;
        }
        if (ax.length >= 4) {
          const rx = axisToI16(ax[2]);
          const ry = axisToI16(-ax[3]);
          if (Math.abs(rx) > Math.abs(axes[2])) axes[2] = rx;
          if (Math.abs(ry) > Math.abs(axes[3])) axes[3] = ry;
        }
      }
    }

    return {mask: mask >>> 0, axes, name};
  };

  const renderLegend = (doc, container, legend) => {
    container.textContent = '';
    legend.forEach((item, idx) => {
      if (idx > 0) container.appendChild(doc.createTextNode(' · '));
      for (const k of item.keys) {
        const kbd = doc.createElement('kbd');
        kbd.textContent = k;
        container.appendChild(kbd);
      }
      container.appendChild(doc.createTextNode(` ${item.label}`));
    });
  };

  const init = () => {
    const box = document.querySelector('[data-wasm-demo]');
    if (!box) return;
    const wasmUrl = safeWasmUrl(box.dataset.wasmUrl);
    if (!wasmUrl) return;
    const expectedBytes = Number(box.dataset.wasmBytes || 0);
    const metaCommit = String(box.dataset.wasmCommit || '');

    const $ = (id) => document.getElementById(id);
    const fileInput = $('try-rom');
    const collapsed = $('try-collapsed');
    const expanded = $('try-expanded');
    const errEl = $('try-err');
    const fileNameEl = $('try-file-name');
    const stage = $('try-stage');
    const screen = $('try-screen');
    const audioHint = $('try-audio-hint');
    const muteBtn = $('try-mute');
    const keysList = $('try-keys-list');
    const gpEl = $('try-gp');
    if (!fileInput || !collapsed || !expanded || !screen) return;

    const ctx = screen.getContext('2d', {alpha: false});
    const enc = new TextEncoder();
    const dec = new TextDecoder();

    let compiledMod = null;
    let wasmRawBytes = expectedBytes;
    let wasmImportCount = 0;

    let w = null;
    let hello = null;
    let handle = 0;
    let running = false;
    let rafId = 0;
    let statsTimer = 0;
    let muted = false;
    let romBytes = null;
    let romName = '';
    let imgData = null;
    let lastW = 0;
    let lastH = 0;
    let lastRate = 0;
    let keyPairs = [];
    let keyMask = 0;
    let pointerDown = false;

    let audioCtx = null;
    let gainNode = null;
    let workletNode = null;
    let scriptNode = null;
    let audioMode = 'none';

    const RING_CAP = 32768;
    const RING_MASK = RING_CAP - 1;
    const ring = {
      L: new Float32Array(RING_CAP),
      R: new Float32Array(RING_CAP),
      writeIdx: 0,
      readIdx: 0,
      phase: 0,
      smoothErr: 0,
      primed: false,
      srcRate: 48000,
      lastL: 0,
      lastR: 0,
    };

    const showError = (msg) => {
      if (!errEl) return;
      errEl.textContent = msg || '';
      errEl.hidden = !msg;
    };

    const ensureCompiled = async () => {
      if (compiledMod) return compiledMod;
      const resp = await fetch(wasmUrl);
      if (!resp.ok) {
        throw new Error(`Could not load WebAssembly core (HTTP ${resp.status}).`);
      }
      let mod = null;
      if (typeof WebAssembly.compileStreaming === 'function') {
        try {
          mod = await WebAssembly.compileStreaming(resp.clone());
        } catch {
          mod = null;
        }
      }
      if (!mod) {
        const buf = await resp.arrayBuffer();
        wasmRawBytes = buf.byteLength;
        mod = await WebAssembly.compile(buf);
      } else if (!wasmRawBytes) {
        const cl = Number(resp.headers.get('content-length') || 0);
        if (cl > 0) wasmRawBytes = cl;
      }
      wasmImportCount = WebAssembly.Module.imports(mod).length;
      compiledMod = mod;
      return mod;
    };

    const clearAudio = () => {
      if (workletNode) workletNode.port.postMessage({type: 'clear'});
      ring.writeIdx = 0;
      ring.readIdx = 0;
      ring.phase = 0;
      ring.smoothErr = 0;
      ring.primed = false;
      ring.lastL = 0;
      ring.lastR = 0;
    };

    const setupScriptFallback = () => {
      if (scriptNode || !audioCtx || typeof audioCtx.createScriptProcessor !== 'function') return;
      scriptNode = audioCtx.createScriptProcessor(1024, 0, 2);
      scriptNode.onaudioprocess = (ev) => {
        const outL = ev.outputBuffer.getChannelData(0);
        const outR = ev.outputBuffer.getChannelData(1);
        const len = outL.length;
        const target = Math.max(256, Math.round(ring.srcRate * 0.06));
        const prime = Math.max(128, Math.round(ring.srcRate * 0.032));
        const avail = ring.writeIdx - ring.readIdx;
        if (!ring.primed) {
          if (avail >= prime) ring.primed = true;
          else {
            outL.fill(0);
            outR.fill(0);
            return;
          }
        }
        const err = Math.max(-1, Math.min(1, (avail - target) / target));
        ring.smoothErr += (err - ring.smoothErr) * 0.03;
        const step = (ring.srcRate / audioCtx.sampleRate) * (1 + ring.smoothErr * 0.006);
        for (let i = 0; i < len; i++) {
          if (ring.writeIdx - ring.readIdx < 2) {
            ring.lastL *= 0.985;
            ring.lastR *= 0.985;
            outL[i] = ring.lastL;
            outR[i] = ring.lastR;
          } else {
            const i0 = ring.readIdx & RING_MASK;
            const i1 = (ring.readIdx + 1) & RING_MASK;
            const p = ring.phase;
            const sL = ring.L[i0] + (ring.L[i1] - ring.L[i0]) * p;
            const sR = ring.R[i0] + (ring.R[i1] - ring.R[i0]) * p;
            ring.lastL = sL;
            ring.lastR = sR;
            outL[i] = sL;
            outR[i] = sR;
            const nextP = p + step;
            const adv = nextP | 0;
            ring.readIdx += adv;
            ring.phase = nextP - adv;
          }
        }
      };
      scriptNode.connect(gainNode);
      audioMode = 'script';
    };

    const ensureAudio = () => {
      if (!audioCtx) {
        const AC = window.AudioContext || window.webkitAudioContext;
        if (!AC) return;
        audioCtx = new AC();
        gainNode = audioCtx.createGain();
        gainNode.gain.value = muted ? 0 : 0.7;
        gainNode.connect(audioCtx.destination);
        if (audioCtx.audioWorklet && typeof AudioWorkletNode === 'function') {
          audioCtx.audioWorklet
            .addModule('/assets/audio-worklet.js')
            .then(() => {
              if (!audioCtx || !gainNode) return;
              workletNode = new AudioWorkletNode(audioCtx, 'emuforge-audio-processor', {
                numberOfInputs: 0,
                numberOfOutputs: 1,
                outputChannelCount: [2],
              });
              workletNode.connect(gainNode);
              audioMode = 'worklet';
            })
            .catch(() => setupScriptFallback());
        } else {
          setupScriptFallback();
        }
      }
      if (audioCtx && audioCtx.state === 'suspended') {
        audioCtx
          .resume()
          .then(() => {
            if (audioCtx && audioCtx.state === 'running' && audioHint) audioHint.hidden = true;
          })
          .catch(() => {});
      } else if (audioCtx && audioCtx.state === 'running' && audioHint) {
        audioHint.hidden = true;
      }
    };

    const pushAudio = (pcm, frames, rate) => {
      if (!audioCtx || audioCtx.state !== 'running' || frames <= 0) return;
      const inv = 1 / 32768;
      if (audioMode === 'worklet' && workletNode) {
        const f32 = new Float32Array(frames * 2);
        for (let i = 0; i < frames * 2; i++) f32[i] = pcm[i] * inv;
        workletNode.port.postMessage({pcm: f32, rate}, [f32.buffer]);
      } else if (audioMode === 'script') {
        ring.srcRate = rate;
        for (let i = 0; i < frames; i++) {
          const slot = ring.writeIdx & RING_MASK;
          ring.L[slot] = pcm[i * 2] * inv;
          ring.R[slot] = pcm[i * 2 + 1] * inv;
          ring.writeIdx++;
        }
        const target = Math.round(rate * 0.06);
        if (ring.writeIdx - ring.readIdx > RING_CAP - 2048) {
          ring.readIdx = ring.writeIdx - target;
          ring.phase = 0;
        }
      }
    };

    const writeTemp = (bytes) => {
      if (!bytes.length) return 0;
      const ptr = w.emuforge_alloc(bytes.length);
      if (!ptr) throw new Error('WebAssembly memory allocation failed.');
      new Uint8Array(w.memory.buffer, ptr, bytes.length).set(bytes);
      return ptr;
    };

    const openSession = () => {
      if (handle) {
        w.emuforge_close(handle);
        handle = 0;
      }
      const now = new Date();
      const localSecs = Math.floor((now.getTime() - now.getTimezoneOffset() * 60000) / 1000);
      w.emuforge_set_time(BigInt(Math.max(0, localSecs)));
      const nameBytes = enc.encode(romName || 'game');
      const romPtr = writeTemp(romBytes);
      const namePtr = writeTemp(nameBytes);
      try {
        handle = w.emuforge_open(romPtr, romBytes.length, namePtr, nameBytes.length, 0, 0);
      } finally {
        if (namePtr) w.emuforge_dealloc(namePtr, nameBytes.length);
        if (romPtr) w.emuforge_dealloc(romPtr, romBytes.length);
      }
      if (!handle) {
        const ep = w.emuforge_last_error_ptr();
        const el = w.emuforge_last_error_len();
        let msg = 'Could not open this file.';
        if (el > 0) {
          const raw = dec.decode(new Uint8Array(w.memory.buffer, ep, el));
          try {
            const parsed = JSON.parse(raw);
            if (parsed && parsed.text) msg = parsed.text;
          } catch {
            if (raw) msg = raw;
          }
        }
        throw new Error(msg);
      }
      w.emuforge_plug(handle, 1);
    };

    let targetFps = 60;
    let stepMs = 1000 / 60;
    let prevRaf = 0;
    let accum = 0;
    let stepCount = 0;
    let lastReportFrames = 0;
    let lastReportAt = 0;
    let workMsAcc = 0;
    let workMsN = 0;
    let lastGpText = '';

    const stopEmulator = () => {
      running = false;
      if (rafId) {
        cancelAnimationFrame(rafId);
        rafId = 0;
      }
      if (statsTimer) {
        clearInterval(statsTimer);
        statsTimer = 0;
      }
      if (handle && w) {
        try {
          w.emuforge_close(handle);
        } catch {}
      }
      handle = 0;
      w = null;
      hello = null;
      keyMask = 0;
      pointerDown = false;
      lastW = 0;
      lastH = 0;
      lastRate = 0;
      if (workletNode) {
        try {
          workletNode.disconnect();
        } catch {}
        workletNode = null;
      }
      if (scriptNode) {
        try {
          scriptNode.disconnect();
          scriptNode.onaudioprocess = null;
        } catch {}
        scriptNode = null;
      }
      if (audioCtx) {
        try {
          audioCtx.close();
        } catch {}
        audioCtx = null;
        gainNode = null;
      }
      audioMode = 'none';
      expanded.hidden = true;
      collapsed.hidden = false;
      fileInput.value = '';
    };

    const renderFrame = () => {
      const t0 = performance.now();
      let pads = [];
      try {
        pads = navigator.getGamepads ? navigator.getGamepads() : [];
      } catch {
        pads = [];
      }
      const gp = mapGamepads(pads, hello ? hello.buttons : []);
      const gpText = gp.name
        ? `Gamepad: ${gp.name.length > 34 ? `${gp.name.slice(0, 33)}…` : gp.name}`
        : 'Gamepad: none';
      if (gpEl && gpText !== lastGpText) {
        lastGpText = gpText;
        gpEl.textContent = gpText;
        gpEl.classList.toggle('connected', !!gp.name);
      }
      const buttons = (remapCanon(keyMask, keyPairs) | gp.mask) >>> 0;
      if (buttons) ensureAudio();
      w.emuforge_set_input(
        handle,
        0,
        buttons,
        gp.axes[0] || 0,
        gp.axes[1] || 0,
        gp.axes[2] || 0,
        gp.axes[3] || 0,
      );
      const rc = w.emuforge_step(handle);
      if (rc !== 0) {
        stopEmulator();
        showError('The emulator stopped while running this file.');
        return;
      }
      const width = w.emuforge_picture_width(handle);
      const height = w.emuforge_picture_height(handle);
      const ptr = w.emuforge_picture_ptr(handle);
      if (width > 0 && height > 0) {
        if (width !== lastW || height !== lastH) {
          screen.width = width;
          screen.height = height;
          imgData = ctx.createImageData(width, height);
          lastW = width;
          lastH = height;
        }
        imgData.data.set(new Uint8ClampedArray(w.memory.buffer, ptr, width * height * 4));
        ctx.putImageData(imgData, 0, 0);
      }

      const sFrames = w.emuforge_sound_frames(handle);
      const sRate = w.emuforge_sound_rate(handle);
      const sPtr = w.emuforge_sound_ptr(handle);
      lastRate = sRate;
      if (sFrames > 0) {
        pushAudio(new Int16Array(w.memory.buffer, sPtr, sFrames * 2), sFrames, sRate);
      }

      workMsAcc += performance.now() - t0;
      workMsN++;
      stepCount++;
    };

    const tick = (ts) => {
      if (!running) return;
      if (!prevRaf) prevRaf = ts;
      const dt = Math.min(50, Math.max(0, ts - prevRaf));
      prevRaf = ts;
      if (dt >= 14.5 && dt <= 18.8) {
        renderFrame();
        accum = 0;
      } else {
        accum += dt;
        let steps = 0;
        while (accum >= stepMs && steps < 2) {
          renderFrame();
          accum -= stepMs;
          steps++;
        }
        if (accum > stepMs * 2) accum = 0;
      }
      if (running) rafId = requestAnimationFrame(tick);
    };

    const updatePerf = () => {
      if (!running || !w) return;
      const now = performance.now();
      const elapsed = (now - lastReportAt) / 1000;
      lastReportAt = now;
      const df = stepCount - lastReportFrames;
      lastReportFrames = stepCount;
      const fps = elapsed > 0 ? df / elapsed : 0;
      const avgMs = workMsN ? workMsAcc / workMsN : 0;
      workMsAcc = 0;
      workMsN = 0;
      const budgetMs = targetFps > 0 ? 1000 / targetFps : 16.6667;
      const budgetPct = (avgMs / budgetMs) * 100;
      const memMiB = w.memory.buffer.byteLength / 1048576;

      $('p-fps').textContent = `${fps.toFixed(1)} fps`;
      $('p-frame').textContent = `${avgMs.toFixed(2)} ms · ${budgetPct.toFixed(1)}% budget`;
      $('p-mem').textContent = `${memMiB.toFixed(2)} MiB`;
      $('p-video').textContent = lastW && lastH ? `${lastW}×${lastH}` : '—';
      $('p-audio').textContent = lastRate ? `${(lastRate / 1000).toFixed(0)} kHz stereo` : '—';
    };

    const sendPointer = (ev, pressed) => {
      if (!running || !w || !handle || typeof w.emuforge_set_pointer !== 'function') return;
      if (!lastW || !lastH) return;
      const rect = screen.getBoundingClientRect();
      if (!rect.width || !rect.height) return;
      const scale = Math.min(rect.width / lastW, rect.height / lastH);
      const drawW = lastW * scale;
      const drawH = lastH * scale;
      const offX = (rect.width - drawW) / 2;
      const offY = (rect.height - drawH) / 2;
      const x = Math.floor((ev.clientX - rect.left - offX) / scale);
      const y = Math.floor((ev.clientY - rect.top - offY) / scale);
      const inside = x >= 0 && x < lastW && y >= 0 && y < lastH;
      w.emuforge_set_pointer(handle, inside ? 1 : 0, inside ? x : 0, inside ? y : 0, pressed && inside ? 1 : 0, 0);
    };

    const startFile = async (file) => {
      if (!file) return;
      showError('');
      try {
        const bytes = new Uint8Array(await file.arrayBuffer());
        const mod = await ensureCompiled();
        if (running) stopEmulator();
        const inst = await WebAssembly.instantiate(mod, {});
        w = inst.exports;
        const ver = w.emuforge_interface();
        if (ver !== INTERFACE) {
          throw new Error(`Unsupported WebAssembly interface version (${ver}).`);
        }
        const hPtr = w.emuforge_hello_ptr();
        const hLen = w.emuforge_hello_len();
        hello = JSON.parse(dec.decode(new Uint8Array(w.memory.buffer, hPtr, hLen)));
        const bindings = buildKeyBindings(hello.buttons);
        keyPairs = bindings.pairs;
        if (keysList) renderLegend(document, keysList, bindings.legend);

        romBytes = bytes;
        romName = file.name;
        openSession();

        targetFps = w.emuforge_frame_rate(handle) || 60;
        stepMs = 1000 / targetFps;
        const aspect = w.emuforge_aspect(handle);
        if (stage && aspect && aspect >= 0.4 && aspect <= 3.0) {
          stage.style.aspectRatio = String(aspect);
        }

        if (fileNameEl) fileNameEl.textContent = file.name;
        const commit = (hello.emulator && hello.emulator.commit) || metaCommit || 'wasm';
        $('p-core').textContent = formatBytes(wasmRawBytes);
        $('p-core-sub').textContent = `${wasmImportCount} imports · ${commit}`;
        $('p-fps').textContent = 'Starting…';
        $('p-frame').textContent = `${targetFps.toFixed(1)} Hz target`;
        $('p-mem').textContent = `${(w.memory.buffer.byteLength / 1048576).toFixed(2)} MiB`;

        collapsed.hidden = true;
        expanded.hidden = false;

        ensureAudio();
        if (audioHint) audioHint.hidden = !!(audioCtx && audioCtx.state === 'running');

        stepCount = 0;
        lastReportFrames = 0;
        workMsAcc = 0;
        workMsN = 0;
        prevRaf = 0;
        accum = 0;
        lastReportAt = performance.now();

        renderFrame();
        updatePerf();
        running = true;
        screen.focus();
        rafId = requestAnimationFrame(tick);
        statsTimer = setInterval(updatePerf, 500);
      } catch (err) {
        stopEmulator();
        showError(err && err.message ? err.message : String(err));
      }
    };

    box.querySelectorAll('[data-try-open]').forEach((btn) => {
      btn.addEventListener('click', () => fileInput.click());
    });

    fileInput.addEventListener('change', (e) => {
      const f = e.target.files && e.target.files[0];
      if (f) startFile(f);
    });

    let dragDepth = 0;
    box.addEventListener('dragenter', (e) => {
      e.preventDefault();
      dragDepth++;
      box.classList.add('dragover');
    });
    box.addEventListener('dragover', (e) => {
      e.preventDefault();
    });
    box.addEventListener('dragleave', () => {
      dragDepth = Math.max(0, dragDepth - 1);
      if (!dragDepth) box.classList.remove('dragover');
    });
    box.addEventListener('drop', (e) => {
      e.preventDefault();
      dragDepth = 0;
      box.classList.remove('dragover');
      const f = e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files[0];
      if (f) startFile(f);
    });

    const closeBtn = $('try-close');
    if (closeBtn) {
      closeBtn.addEventListener('click', () => {
        showError('');
        stopEmulator();
      });
    }
    const resetBtn = $('try-reset');
    if (resetBtn) {
      resetBtn.addEventListener('click', () => {
        if (!running || !w) return;
        clearAudio();
        openSession();
        renderFrame();
        screen.focus();
      });
    }
    if (muteBtn) {
      muteBtn.addEventListener('click', () => {
        muted = !muted;
        muteBtn.textContent = muted ? 'Unmute' : 'Mute';
        muteBtn.setAttribute('aria-pressed', String(muted));
        if (gainNode) gainNode.gain.value = muted ? 0 : 0.7;
      });
    }
    const fullBtn = $('try-full');
    if (fullBtn && stage) {
      fullBtn.addEventListener('click', () => {
        if (document.fullscreenElement) document.exitFullscreen();
        else if (stage.requestFullscreen) stage.requestFullscreen();
        screen.focus();
      });
    }
    if (audioHint) {
      audioHint.addEventListener('click', () => {
        ensureAudio();
        screen.focus();
      });
    }
    screen.addEventListener('pointerdown', (e) => {
      pointerDown = true;
      ensureAudio();
      screen.focus();
      sendPointer(e, true);
    });
    screen.addEventListener('pointermove', (e) => {
      if (pointerDown) sendPointer(e, true);
    });
    window.addEventListener('pointerup', (e) => {
      if (pointerDown) {
        pointerDown = false;
        sendPointer(e, false);
      }
    });

    window.addEventListener('keydown', (e) => {
      if (!running) return;
      if (
        e.target &&
        (e.target.tagName === 'INPUT' ||
          e.target.tagName === 'SELECT' ||
          e.target.tagName === 'TEXTAREA')
      ) {
        return;
      }
      if (e.code in KEY_TO_CANON) {
        ensureAudio();
        keyMask |= 1 << KEY_TO_CANON[e.code];
        e.preventDefault();
      }
    });
    window.addEventListener('keyup', (e) => {
      if (e.code in KEY_TO_CANON) {
        keyMask &= ~(1 << KEY_TO_CANON[e.code]);
        if (running) e.preventDefault();
      }
    });
    window.addEventListener('blur', () => {
      keyMask = 0;
    });
  };

  if (typeof module === 'object' && module.exports) {
    module.exports = {
      safeWasmUrl,
      formatBytes,
      buildKeyBindings,
      remapCanon,
      mapGamepads,
      renderLegend,
    };
  }
  if (typeof document !== 'undefined') {
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
    else init();
  }
})();
