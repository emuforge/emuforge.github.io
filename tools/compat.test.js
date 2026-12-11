// node --test tools/: what assets/compat.js works out without a page.
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const c = require('../assets/compat.js');

test('a state says what a reader needs first', () => {
  const t = (stage, outcome, broke = false) => c.state({stage, outcome, broke});
  assert.equal(t(null, null), 'untested');
  assert.equal(t('in-game', 'running', true), 'broke');
  assert.equal(t('nothing', 'running'), 'none');
  assert.equal(t('playable', 'fatal'), 'playable');
  assert.equal(t('in-game', 'fatal'), 'in-game');
  assert.equal(t('responds', 'fatal'), 'stops');
  assert.equal(t('responds', 'running'), 'responds');
  assert.equal(t('picture', 'running'), 'starts');
});

test('what stops games is grouped by cause, the biggest first, with those that show nothing', () => {
  const titles = [
    {id: 'a', outcome: 'fatal', reason: 'opcode', stage: 'picture'},
    {id: 'b', outcome: 'fatal', reason: 'opcode', stage: 'picture'},
    {id: 'c', outcome: 'crashed', stage: 'nothing'},
    {id: 'd', outcome: 'running', stage: 'nothing'},
    {id: 'e', outcome: 'running', stage: 'in-game'},
  ];
  const groups = c.causes(titles, {fatal: 'The emulator stopped the game', crashed: 'The emulator crashed'});
  assert.deepEqual(groups.map((g) => [g.name, g.reason, g.titles.map((t) => t.id).join('')]), [
    ['The emulator stopped the game', 'opcode', 'ab'],
    ['The emulator crashed', '', 'c'],
    ['Keeps running without a picture', '', 'd'],
  ]);
});

test('a search finds names, initials, numbers as words and one slip', () => {
  const titles = [
    {id: 'kotor', name: 'Star Wars: Knights of the Old Republic'},
    {id: 'ff2', name: 'Final Fantasy II', aliases: ['Final Fantasy 2']},
    {id: 'monaco-gp', name: 'Monaco GP'},
    {id: 'pinball-constructor', name: 'Powershot Pinball Constructor'},
  ].map((t, n) => c.searchable(t, n, 'in-game'));
  const best = (typed) => titles.map((t) => [c.score(t, c.words(typed)), t.id]).filter(([s]) => s >= 15).sort((a, b) => b[0] - a[0]).map(([, id]) => id);
  assert.deepEqual(best('swkotor').slice(0, 1), ['kotor']);
  assert.deepEqual(best('final fantasy 2'), ['ff2']);
  assert.deepEqual(best('monaco'), ['monaco-gp']);
  assert.deepEqual(best('constructor'), ['pinball-constructor']);
  assert.deepEqual(c.words('constructor toString valueOf'), ['constructor', 'tostring', 'valueof']);
  assert.ok(c.score(titles[2], c.words('monacco')) > 0, 'one slip still matches');
  assert.equal(c.score(titles[2], c.words('zaxxon')), 0);
});

test('addresses from the data never leave the site, and ids are plain', () => {
  assert.equal(c.here('/sgemu-compatibility/media/a-b/0'), '/sgemu-compatibility/media/a-b/0');
  for (const bad of ['//evil.example/x', 'https://evil.example/x', 'javascript:alert(1)', '/a"b', null]) assert.equal(c.here(bad), null, bad);
  assert.equal(c.https('https://tasvideos.org/1M'), 'https://tasvideos.org/1M');
  assert.equal(c.https('javascript:alert(1)'), null);
  assert.equal(c.plain('monaco-gp'), 'monaco-gp');
  for (const bad of ['../x', 'a/b', '', '<x>']) assert.equal(c.plain(bad), null, bad);
});

test('compatibility list and problems render real elements without stringified arrays or nulls', async () => {
  const fs = require('node:fs');
  const path = require('node:path');
  const vm = require('node:vm');
  const script = fs.readFileSync(path.join(__dirname, '..', 'assets', 'compat.js'), 'utf8');

  class FakeElement {
    constructor(tag) {
      this.tag = tag.toLowerCase();
      this.attrs = {};
      this.dataset = {};
      this.children = [];
      this.value = '';
    }
    setAttribute(k, v) {
      this.attrs[k] = String(v);
      if (k.startsWith('data-')) this.dataset[k.slice(5)] = String(v);
    }
    append(...nodes) {
      for (const n of nodes) this.children.push(n instanceof FakeElement ? n : String(n));
    }
    replaceChildren(...nodes) {
      this.children = [];
      this.append(...nodes);
    }
    addEventListener() {}
    querySelector(sel) {
      for (const ch of this.children) {
        if (ch instanceof FakeElement) {
          if (ch.tag === sel) return ch;
          const found = ch.querySelector(sel);
          if (found) return found;
        }
      }
      return null;
    }
    toString() { return '[object HTMLElement]'; }
    allText() {
      return this.children.map((ch) => (ch instanceof FakeElement ? ch.allText() : ch)).join('');
    }
  }

  const words = {
    states: [
      ['in-game', 'In-game', 'Reached gameplay.'],
      ['responds', 'Responds', 'Reacted to input.'],
    ],
    ended: {crashed: 'The emulator crashed'},
    problems: {},
    by: {},
    licenses: {},
  };

  const runView = async (view, payload) => {
    const box = new FakeElement('div');
    box.dataset = {view, emulator: 'ngpemu', console: 'NGP', source: 'emuforge/ngpemu'};
    const wordsEl = {textContent: JSON.stringify(words)};
    const ctx = {
      document: {
        title: '',
        createElement: (tag) => new FakeElement(tag),
        getElementById: (id) => (id === 'compat' ? box : id === 'compat-words' ? wordsEl : null),
        querySelector: () => null,
        querySelectorAll: () => [],
      },
      location: {search: '', pathname: '/emulators/ngpemu/compatibility/'},
      history: {replaceState() {}},
      URLSearchParams,
      fetch: async () => ({ok: true, json: async () => payload}),
    };
    vm.runInNewContext(script, ctx);
    await new Promise((r) => setImmediate(r));
    return box;
  };

  const listBox = await runView('list', [{id: 'sonic', name: 'Sonic', stage: 'in-game', outcome: 'running'}]);
  const dl = listBox.children.find((ch) => ch instanceof FakeElement && ch.tag === 'dl');
  assert.ok(dl, 'renders a <dl> legend');
  assert.deepEqual(dl.children.map((ch) => ch.tag), ['dt', 'dd', 'dt', 'dd']);
  assert.ok(!listBox.allText().includes('[object HTMLElement]'));
  assert.ok(!listBox.allText().includes('null'));

  const probBox = await runView('problems', [{id: 'dead', name: 'Dead', stage: 'nothing', outcome: 'running'}]);
  assert.ok(!probBox.allText().includes('null'), 'problems view omits null when reason is empty');
  assert.ok(probBox.children.some((ch) => ch instanceof FakeElement && ch.tag === 'ul'));
});
