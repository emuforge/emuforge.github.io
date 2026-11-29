// The search of an emulator's documentation. Without this it is not shown.
// What it looks in is fetched when somebody first types. It is put in the
// page as text and never as HTML.
'use strict';
(() => {
  const find = document.getElementById('find'), q = document.getElementById('q');
  const hits = document.getElementById('hits'), article = document.getElementById('article');
  const count = document.getElementById('count');
  const plain = (s) => s.normalize('NFKD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  let index;
  const load = () => {
    index ??= fetch(find.dataset.index).then((r) => {
      if (!r.ok) throw new Error(r.status);
      return r.json();
    }).then((all) => all.map((s) => ({...s, in: [plain(s.title), plain(s.page), plain(s.text)]})));
    return index;
  };
  // Every word has to be in it. A heading counts most, then the page's name.
  const score = (s, words) => {
    let sum = 0;
    for (const w of words) {
      const at = s.in.findIndex((text) => text.includes(w));
      if (at < 0) return 0;
      sum += [9, 4, 1][at];
    }
    return sum;
  };
  const part = (s, words) => {
    const at = Math.max(0, Math.min(...words.map((w) => s.in[2].indexOf(w)).filter((n) => n >= 0), s.text.length) - 60);
    const from = at >= s.text.length - 60 ? 0 : at;
    return (from ? '… ' : '') + s.text.slice(from, from + 180) + (s.text.length > from + 180 ? ' …' : '');
  };
  const show = async () => {
    const typed = q.value, words = plain(typed).split(/\s+/).filter(Boolean);
    hits.replaceChildren();
    hits.hidden = !words.length;
    article.hidden = !!words.length;
    count.textContent = '';
    if (!words.length) return;
    let all;
    try {
      all = await load();
    } catch {
      index = undefined;
      if (typed === q.value) count.textContent = 'The search could not be loaded. Try again.';
      return;
    }
    if (typed !== q.value) return;
    const found = all.map((s) => [score(s, words), s]).filter(([n]) => n).sort((a, b) => b[0] - a[0]);
    count.textContent = found.length === 1 ? '1 result' : found.length > 30 ? `The first 30 of ${found.length} results`
      : found.length ? `${found.length} results` : 'Nothing has all of these words.';
    for (const [, s] of found.slice(0, 30)) {
      const row = document.createElement('li'), a = document.createElement('a');
      const name = document.createElement('b'), page = document.createElement('small'), text = document.createElement('span');
      a.href = s.url;
      name.textContent = s.title;
      page.textContent = s.page;
      text.textContent = part(s, words);
      a.append(name, page, text);
      row.append(a);
      hits.append(row);
    }
  };
  // A result can be on this page, so that following it only moves in it.
  hits.addEventListener('click', (e) => {
    if (e.target.closest('a') && !e.ctrlKey && !e.metaKey && !e.shiftKey) { q.value = ''; show(); }
  });
  q.addEventListener('input', show);
  find.hidden = false;
  if (q.value) show();
})();
