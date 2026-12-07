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
  ].map((t, n) => c.searchable(t, n, 'in-game'));
  const best = (typed) => titles.map((t) => [c.score(t, c.words(typed)), t.id]).filter(([s]) => s >= 15).sort((a, b) => b[0] - a[0]).map(([, id]) => id);
  assert.deepEqual(best('swkotor').slice(0, 1), ['kotor']);
  assert.deepEqual(best('final fantasy 2'), ['ff2']);
  assert.deepEqual(best('monaco'), ['monaco-gp']);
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
