// node --test tools/wasm-demo.test.js: tests assets/wasm-demo.js URL validation,
// dynamic button/gamepad mapping, byte formatting, legend DOM rendering, and asset syntax.
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const w = require('../assets/wasm-demo.js');

test('safeWasmUrl allows only same-origin /wasm/<id>/<id>.wasm paths', () => {
  assert.equal(w.safeWasmUrl('/wasm/snesemu/snesemu.wasm'), '/wasm/snesemu/snesemu.wasm');
  assert.equal(w.safeWasmUrl('/wasm/at00emu/at00emu.wasm'), '/wasm/at00emu/at00emu.wasm');
  for (const bad of [
    'https://evil.example/snesemu.wasm',
    '//evil.example/wasm/snesemu/snesemu.wasm',
    '/wasm/../assets/site.css',
    '/wasm/snesemu/snesemu.wasm?x=1',
    'javascript:alert(1)',
    '/wasm/SNES/snes.wasm',
    '',
    null,
  ]) {
    assert.equal(w.safeWasmUrl(bad), null, String(bad));
  }
});

test('formatBytes formats KiB and MiB cleanly', () => {
  assert.equal(w.formatBytes(0), '—');
  assert.equal(w.formatBytes(-1), '—');
  assert.equal(w.formatBytes(1014006), '990 KiB');
  assert.equal(w.formatBytes(4222242), '4.03 MiB');
});

test('buildKeyBindings and remapCanon adapt dynamically to any core button list', () => {
  const nesButtons = [
    {name: 'A', pad: 'east'},
    {name: 'B', pad: 'south'},
    {name: 'Select', pad: 'select'},
    {name: 'Start', pad: 'start'},
    {name: 'Up', pad: 'up'},
    {name: 'Down', pad: 'down'},
    {name: 'Left', pad: 'left'},
    {name: 'Right', pad: 'right'},
  ];
  const {pairs, legend} = w.buildKeyBindings(nesButtons);
  // Canonical south (bit 0) -> NES B (bit 1); canonical east (bit 1) -> NES A (bit 0).
  assert.equal(w.remapCanon(1 << 0, pairs), 1 << 1);
  assert.equal(w.remapCanon(1 << 1, pairs), 1 << 0);
  // Canonical start (bit 9) -> NES Start (bit 3).
  assert.equal(w.remapCanon(1 << 9, pairs), 1 << 3);
  assert.deepEqual(legend, [
    {keys: ['←', '↑', '↓', '→'], label: 'D-Pad'},
    {keys: ['Z'], label: 'B'},
    {keys: ['X'], label: 'A'},
    {keys: ['Enter'], label: 'Start'},
    {keys: ['Shift'], label: 'Select'},
  ]);

  const singleBtn = [
    {name: 'Up', pad: 'up'},
    {name: 'Fire', pad: 'south'},
  ];
  const single = w.buildKeyBindings(singleBtn);
  assert.deepEqual(single.legend, [
    {keys: ['←', '↑', '↓', '→'], label: 'D-Pad'},
    {keys: ['Z'], label: 'Fire'},
  ]);
});

test('mapGamepads ORs all connected slots and handles sticks and L2/R2 fallback', () => {
  const snesButtons = [
    {name: 'B', pad: 'south'},
    {name: 'A', pad: 'east'},
    {name: 'L', pad: 'l1'},
    {name: 'R', pad: 'r1'},
    {name: 'Up', pad: 'up'},
    {name: 'Right', pad: 'right'},
  ];
  const btn = (pressed) => ({pressed, value: pressed ? 1 : 0});
  const emptyBtns = Array.from({length: 16}, () => btn(false));
  const activeBtns = Array.from({length: 16}, (_, i) => btn(i === 0 || i === 6));
  const pads = [
    // Slot 0: idle virtual HID device
    {connected: true, id: 'Virtual HID', mapping: 'standard', buttons: emptyBtns, axes: [0, 0]},
    // Slot 1: real controller pressing south (0), L2 (6 -> falls back to L1), and stick right+up
    {connected: true, id: 'Real Pad', mapping: 'standard', buttons: activeBtns, axes: [0.9, -0.8]},
  ];

  const mapped = w.mapGamepads(pads, snesButtons);
  assert.equal(mapped.name, 'Virtual HID');
  // Bits: 0 (south/B), 2 (l1/L via L2 fallback), 4 (up), 5 (right)
  assert.equal(mapped.mask, (1 << 0) | (1 << 2) | (1 << 4) | (1 << 5));
  assert.ok(mapped.axes[0] > 25000);
  assert.ok(mapped.axes[1] > 20000);
});

test('renderLegend writes only DOM text nodes and never uses innerHTML', () => {
  const src = fs.readFileSync(path.join(__dirname, '..', 'assets', 'wasm-demo.js'), 'utf8');
  assert.equal(/\.innerHTML\b/.test(src), false, 'wasm-demo.js must never assign innerHTML');

  const workletSrc = fs.readFileSync(
    path.join(__dirname, '..', 'assets', 'audio-worklet.js'),
    'utf8',
  );
  new vm.Script(src, {filename: 'assets/wasm-demo.js'});
  new vm.Script(workletSrc, {filename: 'assets/audio-worklet.js'});

  class Node {
    constructor(tag, text = '') {
      this.tag = tag;
      this._text = text;
      this.children = [];
    }
    set textContent(v) {
      this._text = String(v);
      this.children = [];
    }
    get textContent() {
      return this.children.length ? this.children.map((c) => c.textContent).join('') : this._text;
    }
    appendChild(child) {
      this.children.push(child);
      return child;
    }
  }
  const fakeDoc = {
    createElement: (tag) => new Node(tag),
    createTextNode: (text) => new Node('#text', text),
  };
  const container = new Node('span');
  w.renderLegend(fakeDoc, container, [
    {keys: ['Z'], label: '<img src=x>'},
    {keys: ['Enter'], label: 'Start'},
  ]);
  assert.equal(container.textContent, 'Z <img src=x> · Enter Start');
  assert.equal(container.children.filter((c) => c.tag === 'kbd').length, 2);
});
