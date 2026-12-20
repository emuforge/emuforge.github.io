# emuforge.org

Makes <https://emuforge.org> from the [hub](https://github.com/emuforge/hub)'s
list of emulators (`emulators.json`), and each emulator's logo, newest builds and `docs` folder. How it fits with the other repositories is in
[forge](https://github.com/emuforge/forge#how-it-fits-together).

| Address | What |
|---|---|
| `/` | what emuforge is, how to start with the harness, and a card for each emulator |
| `/emulators/<emulator>/` | an emulator: its builds, what it is, how to work on it, its results and emuforge |
| `/emulators/<emulator>/docs/` | its documentation, with search |
| `/emulators/<emulator>/compatibility/` | its games, with search; with `?game=<id>`, a game |
| `/emulators/<emulator>/compatibility/problems/` | what stops games |
| `/play/`, `/emulators/<emulator>/play/` | how a person plays their own games on a build, and their agent reports how far each got (the harness's `play`) |
| `/hub/` | the hub's API, documented: made by the hub, which the header links to as **Hub API** |

This repository has the organisation's domain, so every other repository's
Pages is under it: `/hub/` is the API, and `/<emulator>-compatibility/` an
emulator's pictures. They are all one origin:
**keep no sign-in or secret in a browser here**, and name no page of this
site like a repository.

- **What games do is read from the hub in the browser,** each time a page is opened, and is never in
  the site's pages: the compatibility pages, an emulator's numbers and the cards' are filled by
  [`assets/compat.js`](assets/compat.js) from `/hub/api/v1/`, so they are as new as the hub, and the
  data is made once. The site's words for it (the states, how a run ended, problems, licenses) are
  made from forge's types and are in each such page as JSON. `node --test tools/compat.test.js`
  checks what the script works out. Without scripts, a page says where the data is.
- Every other page is a file that works without scripts. The documentation's search
  fetches `search.json` when it is used.
- Names can come from strangers. All text is escaped, or set as text by the script, and the
  pages allow no script or picture from elsewhere.
- **An emulator's pages are its own site,** and not emuforge's with another
  name. Its logo comes first, and its icon, titles and colours are its own.
  All of them have the same header, with emuforge's logo at the top right as
  the link back. The rule is in the harness
  ([logos](https://github.com/emuforge/harness/blob/main/guides/logos.md#its-pages)).
- **Documentation is a section of the emulator's site.** Its repository has only
  the Markdown. [`tools/docs.sh`](tools/docs.sh) fetches all of an emulator's
  `docs` from one commit, which each page names, and forge's
  [`forge-docs`](https://github.com/emuforge/forge/tree/main/crates/forge-docs)
  makes the HTML, with no markup of the page's own. What is wrong with a page is
  said in the build, and the site is still made. When `docs` cannot be fetched,
  the build fails and the published site stays.
- **An emulator's first page has its own words,** from `docs/overview.md` in its
  repository. What is the same for all is here: the Stable and Nightly download boxes,
  an in-browser WebAssembly demo when the emulator publishes a `wasm32` build,
  how to start with the harness, and what emuforge is for. [`tools/builds.sh`](tools/builds.sh)
  asks GitHub for each emulator's builds and the emuforge frontend's builds (with its bundled
  `cores` list). **Stable** sits on top (muted when there is none yet), and **Nightly** sits
  below with a grouped dropdown of standalone, frontend (when bundled), RetroArch core and
  WebAssembly downloads. [`assets/downloads.js`](assets/downloads.js) auto-selects the build
  for the visitor's platform and shows a per-platform RetroArch install guide when a RetroArch
  core is chosen (`node --test tools/downloads.test.js`). [`tools/wasm.sh`](tools/wasm.sh)
  extracts each Wasm-capable emulator's `<id>.wasm` and `<id>.json` into `site/wasm/<id>/` so
  [`assets/wasm-demo.js`](assets/wasm-demo.js) and [`assets/audio-worklet.js`](assets/audio-worklet.js)
  can run a visitor's own local file entirely in the browser (`node --test tools/wasm-demo.test.js`),
  fetching the `.wasm` core only when a file is opened. When GitHub cannot be asked, the
  build fails and the published site stays.
- **The Server section is emuserver's newest stable release:** its documentation, the pictures of its
  interface and the demo, which are files of that release. `docs.sh` fetches them, and
  [`src/server.rs`](src/server.rs) makes the pages. How to run it comes from `install.md`, so that the page and the
  guide say the same. Without a release there is no section and no link to it. `SERVER_DIR`,
  `SERVER_SHOWCASE_DIR` and `SERVER_DEMO_DIR` take all of it from folders on this machine.
- **The site finds new builds and documentation by itself,** on a timer, and no
  repository has to tell it. It is set for every 15 minutes, because GitHub leaves out most
  runs of a timer. `publish.yml` can also be run by hand.
- Nothing here names an emulator. Adding one changes nothing. Its logo and
  icon are `assets/logo/<emulator>-text.svg` and `-icon.svg` in its own
  repository, drawn to PNGs at each build. Its colours are read from
  `-text.svg` ([`src/look.rs`](src/look.rs)), so they change with the logo.
  The SVGs are never published.

```
curl -fsSLo emulators.json https://emuforge.org/hub/api/v1/emulators.json
tools/builds.sh emulators.json builds.json    # gh has to be signed in
tools/logos.sh emulators.json logos site
tools/wasm.sh emulators.json builds.json site
tools/docs.sh emulators.json docs    # or put your own in docs/<emulator>/docs, and any word in docs/<emulator>/commit
cargo run --release -- emulators.json builds.json logos docs site && cp -r assets site/assets
python3 -m http.server -d site
```

The code is GPL-3.0-or-later (`COPYING`).
