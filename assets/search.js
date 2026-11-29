// Search and filters for a list of titles. Without this the whole list is
// shown. Words are compared without case, accents or punctuation; II and 2
// are the same; initials match ("kotor"), and so does a word with one slip.
'use strict';
(() => {
  const ROMAN = {ii: '2', iii: '3', iv: '4', v: '5', vi: '6', vii: '7', viii: '8', ix: '9', xxi: '21'};
  const words = (s) => s.normalize('NFKD').replace(/[̀-ͯ]/g, '').toLowerCase()
    .replace(/&/g, ' and ').replace(/['’.]/g, '').split(/[^a-z0-9]+/).filter(Boolean).map((w) => ROMAN[w] || w);
  const near = (a, b) => {
    if (a.length < 5 || Math.abs(a.length - b.length) > 1) return false;
    let i = 0;
    while (i < a.length && a[i] === b[i]) i++;
    const x = a.slice(i), y = b.slice(i);
    return x.slice(1) === y.slice(1) || x.slice(1) === y || x === y.slice(1)
      || (x[0] === y[1] && x[1] === y[0] && x.slice(2) === y.slice(2));
  };
  const list = document.getElementById('list');
  const rows = [...list.children].map((row, order) => {
    const names = row.dataset.names.split('|').map(words);
    return {row, order, id: row.dataset.id, status: row.dataset.status, publisher: row.dataset.publisher,
      all: [...new Set(names.flat())], joined: names.map((n) => n.join('')),
      initials: names.map((n) => n.map((w) => (/^\d+$/.test(w) ? w : w[0])).join(''))};
  });
  // Higher is better, and 0 is no match. Below 15 there was a slip.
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
  const q = document.getElementById('q'), publisher = document.getElementById('publisher');
  const count = document.getElementById('count'), buttons = [...document.querySelectorAll('[data-filter]')];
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
    for (const t of rows) t.row.hidden = true;
    for (const [, t] of found) { t.row.hidden = false; list.append(t.row); }
    count.textContent = found.length === 1 ? '1 game' : found.length ? `${found.length} games`
      : 'No game matches. Try fewer words, or clear the filters.';
    const to = new URLSearchParams(Object.entries({q: q.value, status, publisher: publisher.value}).filter(([, v]) => v));
    history.replaceState(null, '', to.size ? `?${to}` : location.pathname);
  };
  q.addEventListener('input', show);
  publisher.addEventListener('change', show);
  for (const b of buttons) b.addEventListener('click', () => { status = status === b.dataset.filter ? '' : b.dataset.filter; show(); });
  document.getElementById('find').hidden = false;
  show();
})();
