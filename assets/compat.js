// What games do, read from the hub's API (/hub/api/v1/) each time a page is opened, so a page is
// as new as the hub. The site has none of it in its pages: they say where it goes, and the words
// for it are the site's own (the JSON in #compat-words, made from forge's types).
//
// - [data-tested=ID]: an emulator's card, how many of its games were tested
// - [data-facts=ID]: an emulator's page, how its games do
// - #compat[data-view=list]: its games, with search and filters, or one game (?game=ID)
// - #compat[data-view=problems]: what stops its games
//
// Names come from strangers: they are only ever set as text, and addresses are only taken when
// they are of this site, or https for a movie's page.
'use strict';
(() => {
  const API = '/hub/api/v1/';

  // --- What does not need a page (tools/compat.test.js runs these) ---

  const ROMAN = Object.assign(Object.create(null), {ii: '2', iii: '3', iv: '4', v: '5', vi: '6', vii: '7', viii: '8', ix: '9', xxi: '21'});
  // Words are compared without case, accents or punctuation; II and 2 are the same.
  const words = (s) => s.normalize('NFKD').replace(/[̀-ͯ]/g, '').toLowerCase()
    .replace(/&/g, ' and ').replace(/['’.]/g, '').split(/[^a-z0-9]+/).filter(Boolean).map((w) => ROMAN[w] || w);
  // One slip: a letter more, less, other, or two swapped.
  const near = (a, b) => {
    if (a.length < 5 || Math.abs(a.length - b.length) > 1) return false;
    let i = 0;
    while (i < a.length && a[i] === b[i]) i++;
    const x = a.slice(i), y = b.slice(i);
    return x.slice(1) === y.slice(1) || x.slice(1) === y || x === y.slice(1)
      || (x[0] === y[1] && x[1] === y[0] && x.slice(2) === y.slice(2));
  };
  const searchable = (title, order, status) => {
    const names = [title.name, ...(title.aliases || [])].map(words);
    return {title, order, id: title.id, status, publisher: title.publisher || '',
      all: [...new Set(names.flat())], joined: names.map((n) => n.join('')),
      initials: names.map((n) => n.map((w) => (/^\d+$/.test(w) ? w : w[0])).join(''))};
  };
  // Higher is better, and 0 is no match. Below 15 there was a slip. Initials match ("kotor").
  const score = (t, typed) => {
    const joined = typed.join('');
    if (t.id === joined) return 100;
    if (t.joined.includes(joined)) return 90;
    if (t.joined.some((n) => n.startsWith(joined))) return 80;
    if (joined.length > 2 && t.initials.includes(joined)) return 75;
    if (joined.length > 2 && t.initials.some((n) => n.startsWith(joined))) return 60;
    let sum = 0, slip = false;
    for (const w of typed) {
      if (t.all.includes(w)) sum += 3;
      else if (t.all.some((a) => a.startsWith(w))) sum += 2;
      else if (t.all.some((a) => near(w, a))) { sum += 1; slip = true; }
      else { sum = 0; break; }
    }
    if (sum) return slip ? 1 + 10 * sum / (3 * typed.length) : 20 + 30 * sum / (3 * typed.length);
    return joined.length > 3 && t.joined.some((n) => n.includes(joined)) ? 15 : 0;
  };
  // A title's state, as the site's words name them: what a reader needs first.
  const state = (t) => {
    if (!t.stage) return 'untested';
    if (t.broke) return 'broke';
    if (t.stage === 'nothing') return 'none';
    if (t.stage === 'playable') return 'playable';
    if (t.stage === 'in-game') return 'in-game';
    if (t.outcome && t.outcome !== 'running') return 'stops';
    if (t.stage === 'responds') return 'responds';
    return 'starts';
  };
  // What stops games: by how the newest run ended and why, and those that run without a picture.
  // The cause that stops the most comes first.
  const causes = (titles, ended) => {
    const groups = new Map();
    for (const t of titles) {
      if (t.outcome && t.outcome !== 'running') {
        const key = `${t.outcome}\u0000${t.reason || ''}`;
        if (!groups.has(key)) groups.set(key, {name: ended[t.outcome] || t.outcome, reason: t.reason || '', titles: []});
        groups.get(key).titles.push(t);
      }
    }
    const all = [...groups.values()];
    const silent = titles.filter((t) => t.stage === 'nothing' && t.outcome === 'running');
    if (silent.length) all.push({name: 'Keeps running without a picture', reason: '', titles: silent});
    return all.sort((a, b) => b.titles.length - a.titles.length);
  };
  // A place on this site, or nothing: a picture or a link from the data never goes elsewhere.
  const here = (path) => (typeof path === 'string' && /^\/[A-Za-z0-9._~/-]*$/.test(path) && !path.startsWith('//') ? path : null);
  const https = (url) => (typeof url === 'string' && /^https:\/\/[^\s"<>]+$/.test(url) ? url : null);
  const plain = (id) => (typeof id === 'string' && /^[A-Za-z0-9._-]{1,120}$/.test(id) ? id : null);

  const pure = {words, near, searchable, score, state, causes, here, https, plain};
  if (typeof document === 'undefined') {
    module.exports = pure;
    return;
  }

  // --- The page ---

  const said = JSON.parse(document.getElementById('compat-words').textContent);
  const STATES = said.states; // [class, name, about]
  const stateOf = (t) => STATES.find(([c]) => c === state(t)) || STATES[STATES.length - 1];
  const get = (path) => fetch(API + path, {cache: 'no-cache'}).then((r) => (r.ok ? r.json() : Promise.reject(new Error(`${r.status}`))));

  // An element with attributes and children; nested arrays are flattened and null/false omitted.
  const flat = (kids) => kids.flat(Infinity).filter((k) => k !== null && k !== undefined && k !== false);
  const el = (tag, attrs = {}, ...kids) => {
    const e = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs)) if (v !== null && v !== undefined && v !== false) e.setAttribute(k, v);
    for (const kid of flat(kids)) e.append(kid);
    return e;
  };
  const put = (box, ...kids) => box.replaceChildren(...flat(kids));
  const tag = (t) => { const [c, name] = stateOf(t); return el('span', {class: `s ${c}`}, name); };
  const failed = (box, what) => put(box, el('p', {}, `The hub could not be read, so ${what} cannot be shown now. Try again in a minute, or read `,
    el('a', {href: '/hub/'}, 'the API'), ' directly.'));
  const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;

  // An emulator's card on the first page.
  const cards = (all) => {
    for (const p of document.querySelectorAll('[data-tested]')) {
      const s = all.find((e) => e.emulator.id === p.dataset.tested);
      if (!s || !s.tested) { p.replaceChildren(el('span', {class: 'dim'}, 'No results yet')); continue; }
      const of = s.tested === s.titles ? '' : ` of ${s.titles}`;
      p.replaceChildren(el('a', {href: `/emulators/${s.emulator.id}/compatibility/`}, `${s.tested}${of} ${s.titles === 1 ? 'game' : 'games'} tested`));
    }
  };

  // How an emulator's games do, on its page.
  const facts = (all) => {
    for (const box of document.querySelectorAll('[data-facts]')) {
      const s = all.find((e) => e.emulator.id === box.dataset.facts);
      if (!s || !s.updated || !s.commit) { box.replaceChildren(el('p', {}, 'No results yet.')); continue; }
      const base = `/emulators/${s.emulator.id}/compatibility/`;
      const commit = plain(s.commit);
      put(box,
        el('div', {class: 'facts'}, ...[[s.titles, 'games listed'], [s.tested, 'tested'], [s.lasted, 'showed a picture and kept running'], [s.broke, 'may have broken']]
          .map(([n, what]) => el('div', {}, el('b', {}, String(n)), what))),
        el('p', {class: 'dim'}, `Last results: ${s.updated}, build `,
          el('a', {href: `https://github.com/${box.dataset.source}/commit/${commit}`}, el('code', {}, commit)), '.'),
        s.titles ? el('p', {}, el('a', {href: base}, 'Find a game'), ' or see ', el('a', {href: `${base}problems/`}, 'what stops games'), '.') : null);
    }
  };

  // An emulator's games, with search and filters. The address keeps what was asked.
  const list = (box, titles) => {
    document.title = `${box.dataset.emulator} compatibility`;
    if (!titles.length) {
      box.replaceChildren(el('h1', {}, 'Does your game run?'), el('p', {}, 'No results yet. They come from people who run their own games, and ',
        el('a', {href: '/play/'}, 'anyone can help'), '.'));
      return;
    }
    const q = el('input', {id: 'q', type: 'search', placeholder: 'Name, initials or title ID', 'aria-label': 'Find a game', autocomplete: 'off'});
    const buttons = STATES.map(([c, name, about]) => el('button', {type: 'button', 'data-filter': c, 'aria-pressed': 'false', title: about}, el('span', {class: `s ${c}`}, name), ' ', el('b')));
    const publishers = [...new Set(titles.map((t) => t.publisher).filter(Boolean))].sort();
    const publisher = el('select', {id: 'publisher', 'aria-label': 'Publisher'}, el('option', {value: ''}, 'All publishers'), publishers.map((p) => el('option', {}, p)));
    const count = el('p', {id: 'count', class: 'dim', role: 'status'});
    const rows = titles.map((t, order) => {
      const s = searchable(t, order, state(t));
      const picture = here(t.picture);
      s.row = el('li', {}, el('a', {href: `?game=${encodeURIComponent(t.id)}`},
        picture ? el('img', {src: `${picture}.webp`, alt: '', width: 96, height: 72, loading: 'lazy'}) : el('i'),
        el('span', {}, el('b', {}, t.name), el('small', {}, t.publisher || '')), tag(t)));
      return s;
    });
    const ul = el('ul', {class: 'list', id: 'list'});
    put(box, el('h1', {}, 'Does your game run?'), el('div', {id: 'find'}, q, el('div', {class: 'bar'}, buttons), publisher, count), ul,
      el('h2', {}, 'What the states mean'), el('dl', {}, STATES.flatMap(([c, name, about]) => [el('dt', {}, el('span', {class: `s ${c}`}, name)), el('dd', {}, about)])));
    const at = new URLSearchParams(location.search);
    let status = at.get('status') || '';
    q.value = at.get('q') || '';
    publisher.value = at.get('publisher') || '';
    const show = () => {
      const typed = words(q.value);
      let found = rows.map((t) => [typed.length ? score(t, typed) : 1, t]).filter(([s]) => s);
      if (typed.length && found.some(([s]) => s >= 15)) found = found.filter(([s]) => s >= 15);
      found = found.filter(([, t]) => !publisher.value || t.publisher === publisher.value);
      for (const b of buttons) {
        b.setAttribute('aria-pressed', String(b.dataset.filter === status));
        b.querySelector('b').textContent = found.filter(([, t]) => t.status === b.dataset.filter).length;
      }
      if (status) found = found.filter(([, t]) => t.status === status);
      found.sort((a, b) => b[0] - a[0] || a[1].order - b[1].order);
      ul.replaceChildren(...found.map(([, t]) => t.row));
      count.textContent = found.length === 1 ? '1 game' : found.length ? `${found.length} games`
        : 'No game matches. Try fewer words, or clear the filters.';
      const to = new URLSearchParams(Object.entries({q: q.value, status, publisher: publisher.value}).filter(([, v]) => v));
      history.replaceState(null, '', to.size ? `?${to}` : location.pathname);
    };
    q.addEventListener('input', show);
    publisher.addEventListener('change', show);
    for (const b of buttons) b.addEventListener('click', () => { status = status === b.dataset.filter ? '' : b.dataset.filter; show(); });
    show();
  };

  // Everything about one game.
  const game = (box, d) => {
    const t = d.entry, source = box.dataset.source;
    const [c, label, about] = stateOf(t);
    document.title = `${t.name} on ${box.dataset.emulator}`;
    const parts = [el('p', {}, el('a', {href: location.pathname}, `All ${box.dataset.console} games`)),
      el('h1', {}, t.name), el('p', {class: 'dim'}, t.publisher || ''),
      el('div', {class: 'box'}, el('p', {}, el('b', {class: `s ${c}`}, label)), el('p', {}, about),
        t.outcome && t.outcome !== 'running' ? el('p', {}, `${said.ended[t.outcome] || t.outcome}. `, el('a', {href: 'problems/'}, 'Games with the same problem')) : null,
        t.reason ? el('p', {}, el('code', {}, t.reason)) : null)];
    if ((d.known || []).length) {
      parts.push(el('h2', {}, 'Known problems'), el('ul', {}, d.known.map((k) =>
        el('li', {}, said.problems[k.problem] || k.problem, k.release ? [' (', el('code', {}, k.release), ')'] : null))));
    }
    const shots = (d.pictures || []).map(here).filter(Boolean);
    if (shots.length) {
      parts.push(el('ul', {class: 'shots'}, shots.map((p, n) => el('li', {}, el('a', {href: `${p}.webp`},
        el('img', {src: `${p}.webp`, alt: `${t.name}, picture ${n + 1}`, width: 320, height: 240, loading: 'lazy'}))))));
    }
    if ((d.results || []).length) {
      const rows = d.results.map((r) => {
        const run = r.run, commit = plain(r.commit);
        const picture = run.first_picture == null ? 'No picture' : `First picture after ${run.first_picture.toFixed(1)} s`;
        const movie = run.movie && https(run.movie.source) ? el('small', {}, 'Run to its end by ', el('a', {href: https(run.movie.source)}, 'a movie'),
          ` by ${run.movie.authors.join(', ')} (`, el('a', {href: (said.licenses[run.movie.license] || [])[1] || null}, (said.licenses[run.movie.license] || [run.movie.license])[0]), ')') : null;
        return el('tr', {}, el('td', {}, r.date),
          el('td', {}, el('a', {href: `https://github.com/${source}/commit/${commit}`}, el('code', {}, commit))),
          el('td', {}, said.by[run.method] || run.method),
          el('td', {}, said.ended[run.outcome] || run.outcome, el('small', {}, `${picture}, ran for ${Math.round(run.seconds)} s`), movie),
          el('td', {}, r.host.cpu, el('small', {}, `${r.host.os} ${r.host.arch}, ${run.backend}`)));
      });
      parts.push(el('h2', {}, 'Results'), el('div', {class: 'wide'}, el('table', {},
        el('tr', {}, ['Date', 'Build', 'Run by', 'What happened', 'Machine'].map((h) => el('th', {}, h))), rows)));
    }
    const issues = `https://github.com/${source}/issues`;
    parts.push(el('h2', {}, 'About this game'),
      el('p', {}, 'Title ID ', el('code', {}, t.id), (t.aliases || []).length ? `. Also known as ${t.aliases.join(', ')}` : ''),
      el('p', {}, el('a', {href: `${issues}?q=${encodeURIComponent(`is:issue ${t.id}`)}`}, 'Known issues'), ' or ',
        el('a', {href: `${issues}/new?title=${encodeURIComponent(`${t.name} (${t.id})`)}`}, 'report a problem'), '.'),
      el('p', {class: 'dim'}, 'From ', el('a', {href: `${API}${box.dataset.emulator}/titles/${encodeURIComponent(t.id)}.json`}, 'the hub'), ', as it is now.'));
    put(box, parts);
  };

  // What stops an emulator's games.
  const problems = (box, titles) => {
    const groups = causes(titles, said.ended);
    const parts = [el('h1', {}, 'What stops games'), el('p', {}, "From each game's newest result. The cause that stops the most games comes first. Games with the same error can still have different causes.")];
    if (!groups.length) parts.push(el('p', {}, 'Nothing has stopped a game yet.'));
    for (const g of groups) {
      parts.push(el('h2', {}, `${g.name}: ${plural(g.titles.length, 'game', 'games')}`), g.reason ? el('p', {}, el('code', {}, g.reason)) : null,
        el('ul', {class: 'titles'}, g.titles.map((t) => el('li', {}, el('a', {href: `../?game=${encodeURIComponent(t.id)}`}, t.name)))));
    }
    put(box, parts);
  };

  if (document.querySelector('[data-tested], [data-facts]')) {
    get('emulators.json').then((all) => { cards(all); facts(all); }).catch(() => {
      for (const box of document.querySelectorAll('[data-facts]')) failed(box, 'how its games do');
    });
  }
  const box = document.getElementById('compat');
  if (box) {
    const emulator = box.dataset.emulator;
    const wanted = plain(new URLSearchParams(location.search).get('game'));
    if (box.dataset.view === 'list' && wanted) {
      get(`${emulator}/titles/${wanted}.json`).then((d) => game(box, d)).catch(() => failed(box, 'this game'));
    } else {
      get(`${emulator}/titles.json`).then((titles) => (box.dataset.view === 'problems' ? problems(box, titles) : list(box, titles)))
        .catch(() => failed(box, 'its games'));
    }
  }
})();
