// node --test tools/downloads.test.js: tests assets/downloads.js platform detection, option picking,
// RetroArch guide generation and DOM wiring.
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const d = require('../assets/downloads.js');

test('detectPlatform recognizes desktop and mobile platforms and architectures', () => {
  assert.deepEqual(
    d.detectPlatform({ua: 'Mozilla/5.0 (X11; Linux x86_64) Firefox/130.0', platform: 'Linux x86_64'}),
    {os: 'linux', label: 'Linux (x86-64)', prefs: ['linux-x86_64']},
  );
  assert.deepEqual(
    d.detectPlatform({ua: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)', platform: 'Win32', uadPlatform: 'Windows', arch: 'arm'}),
    {os: 'windows', label: 'Windows (ARM64)', prefs: ['windows-arm64', 'windows-x86_64']},
  );
  assert.deepEqual(
    d.detectPlatform({ua: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)', platform: 'Win32'}),
    {os: 'windows', label: 'Windows (x86-64)', prefs: ['windows-x86_64']},
  );
  assert.deepEqual(
    d.detectPlatform({ua: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)', platform: 'MacIntel'}),
    {os: 'macos', label: 'macOS', prefs: ['macos-universal', 'macos-arm64', 'macos-x86_64']},
  );
  assert.deepEqual(
    d.detectPlatform({ua: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)', platform: 'MacIntel', uadPlatform: 'macOS', arch: 'arm'}),
    {os: 'macos', label: 'macOS (Apple silicon)', prefs: ['macos-arm64', 'macos-universal', 'macos-x86_64']},
  );
  assert.deepEqual(
    d.detectPlatform({ua: 'Mozilla/5.0 (Linux; Android 15; Pixel 9)', platform: 'Linux armv8l'}),
    {os: 'android', label: 'Android (ARM64)', prefs: ['android-arm64']},
  );
  // iPadOS reports MacIntel with touch points > 1: must not be treated as macOS desktop.
  assert.deepEqual(
    d.detectPlatform({ua: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)', platform: 'MacIntel', maxTouchPoints: 5}),
    {os: 'ios', label: 'iOS (ARM64)', prefs: ['ios-arm64']},
  );
});

test('pickOption prefers frontend, then standalone, then core/RetroArch in platform preference order', () => {
  const options = [
    {value: 'win-standalone', kind: 'standalone', platform: 'windows-x86_64'},
    {value: 'linux-appimage', kind: 'standalone', platform: 'linux-x86_64'},
    {value: 'linux-tarball', kind: 'standalone', platform: 'linux-x86_64'},
    {value: 'linux-frontend', kind: 'frontend', platform: 'linux-x86_64'},
    {value: 'linux-ra', kind: 'retroarch', platform: 'linux-x86_64'},
    {value: 'mac-universal', kind: 'standalone', platform: 'macos-universal'},
    {value: 'android-frontend', kind: 'frontend', platform: 'android-arm64'},
    {value: 'ios-frontend', kind: 'frontend', platform: 'ios-arm64'},
  ];

  // Linux prefers emuforge frontend over standalone and RetroArch.
  assert.equal(d.pickOption(options, {prefs: ['linux-x86_64']}).value, 'linux-frontend');
  // Apple silicon falls back to universal macOS standalone when frontend is absent.
  assert.equal(d.pickOption(options, {prefs: ['macos-arm64', 'macos-universal']}).value, 'mac-universal');
  // Android picks frontend APK.
  assert.equal(d.pickOption(options, {prefs: ['android-arm64']}).value, 'android-frontend');
  // iOS picks frontend IPA.
  assert.equal(d.pickOption(options, {prefs: ['ios-arm64']}).value, 'ios-frontend');
  // Unknown platform has no matching build.
  assert.equal(d.pickOption(options, {prefs: []}), null);
});

test('safeReleaseUrl rejects unsafe URLs and retroArchGuide covers every platform', () => {
  const good = 'https://github.com/emuforge/nesemu/releases/download/abc1234/nesemu-abc1234-x86_64-linux-libretro.zip';
  assert.equal(d.safeReleaseUrl(good), good);
  for (const bad of [
    'javascript:alert(1)',
    'https://evil.example/a/b/releases/download/1/2.zip',
    'https://github.com/emuforge/nesemu/releases/download/a"$(id)/x.zip',
    'https://github.com/emuforge/nesemu/releases/download/a;rm/x.zip',
  ]) {
    assert.equal(d.safeReleaseUrl(bad), null, bad);
  }

  for (const [os, needle] of [
    ['linux', 'install-retroarch.sh'],
    ['windows', 'install-retroarch.bat'],
    ['macos', 'install-retroarch.command'],
  ]) {
    const g = d.retroArchGuide(os, good, 'nesemu');
    assert.ok(g.command && g.command.includes(good), `${os} includes exact zip URL`);
    assert.ok(g.command.includes(needle), `${os} runs ${needle}`);
    assert.ok(g.steps.length >= 2);
  }
  const android = d.retroArchGuide('android', good, 'nesemu');
  assert.equal(android.command, null);
  assert.ok(JSON.stringify(android.steps).includes('nesemu_libretro_android.so'));
  assert.ok(JSON.stringify(android.steps).includes('Install or Restore a Core'));
});

test('downloads.js wires select, button href and RetroArch panel without innerHTML', async () => {
  const script = fs.readFileSync(path.join(__dirname, '..', 'assets', 'downloads.js'), 'utf8');

  class FakeElement {
    constructor(tag) {
      this.tag = tag.toLowerCase();
      this.attrs = {};
      this.dataset = {};
      this.children = [];
      this.listeners = {};
      this.hidden = false;
      this.textContent = '';
      this.options = [];
      this.selectedIndex = 0;
    }
    get value() {
      return this.options[this.selectedIndex]?.value || '';
    }
    set value(v) {
      const idx = this.options.findIndex((o) => o.value === v);
      if (idx >= 0) this.selectedIndex = idx;
    }
    setAttribute(k, v) { this.attrs[k] = String(v); }
    append(...nodes) {
      for (const n of nodes) this.children.push(n instanceof FakeElement ? n : String(n));
    }
    replaceChildren(...nodes) {
      this.children = [];
      this.append(...nodes);
    }
    addEventListener(ev, fn) { (this.listeners[ev] ||= []).push(fn); }
    dispatch(ev) { for (const fn of this.listeners[ev] || []) fn(); }
    querySelector(sel) {
      if (sel === '[data-dl-select]') return this._select;
      if (sel === '[data-dl-btn]') return this._btn;
      if (sel === '[data-dl-note]') return this._note;
      if (sel === '[data-dl-ra]') return this._ra;
      return null;
    }
    allText() {
      return this.children.map((c) => (c instanceof FakeElement ? c.allText() : c)).join('');
    }
  }

  const makeOpt = (value, dataset) => ({value, dataset});
  const select = new FakeElement('select');
  select.options = [
    makeOpt('https://github.com/emuforge/nesemu/releases/download/abc1234/nesemu-abc1234-x86_64-windows.zip', {kind: 'standalone', platform: 'windows-x86_64'}),
    makeOpt('https://github.com/emuforge/nesemu/releases/download/abc1234/nesemu-abc1234-x86_64-linux-glibc.AppImage', {kind: 'standalone', platform: 'linux-x86_64'}),
    makeOpt('https://github.com/emuforge/nesemu/releases/download/abc1234/nesemu-abc1234-x86_64-linux-libretro.zip', {kind: 'retroarch', platform: 'linux-x86_64', raOs: 'linux'}),
  ];
  const btn = new FakeElement('a');
  const note = new FakeElement('span');
  const ra = new FakeElement('div');
  ra.hidden = true;
  const box = new FakeElement('div');
  box.dataset = {emulator: 'nesemu', releaseUrl: 'https://github.com/emuforge/nesemu/releases/tag/abc1234'};
  box._select = select;
  box._btn = btn;
  box._note = note;
  box._ra = ra;

  const ctx = {
    document: {
      createElement: (tag) => new FakeElement(tag),
      querySelectorAll: (sel) => (sel === '[data-dl-box]' ? [box] : []),
    },
    navigator: {
      userAgent: 'Mozilla/5.0 (X11; Linux x86_64)',
      platform: 'Linux x86_64',
      maxTouchPoints: 0,
    },
    setTimeout,
  };
  vm.runInNewContext(script, ctx);

  // Auto-selects Linux AppImage, updates button href, keeps RetroArch panel hidden.
  assert.equal(select.value, select.options[1].value);
  assert.equal(btn.attrs.href, select.options[1].value);
  assert.equal(note.textContent, 'Auto-selected for Linux (x86-64). ');
  assert.equal(ra.hidden, true);

  // Selecting the RetroArch option updates button href and reveals the Linux RetroArch guide.
  select.value = select.options[2].value;
  select.dispatch('change');
  assert.equal(btn.attrs.href, select.options[2].value);
  assert.equal(ra.hidden, false);
  const raText = ra.allText();
  assert.ok(raText.includes('Install in RetroArch (Linux)'));
  assert.ok(raText.includes('install-retroarch.sh'));
  assert.ok(raText.includes('nesemu_libretro.so'));

  // Switching back to standalone hides the RetroArch panel again.
  select.value = select.options[0].value;
  select.dispatch('change');
  assert.equal(ra.hidden, true);
  assert.equal(btn.attrs.href, select.options[0].value);
});
