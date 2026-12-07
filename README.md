# emuforge.org

Makes <https://emuforge.org> from the [hub](https://github.com/emuforge/hub)'s
`site.json`, and each emulator's logo, newest builds and `docs` folder. How it fits with the other repositories is in
[forge](https://github.com/emuforge/forge#how-it-fits-together).

| Address | What |
|---|---|
| `/` | what emuforge is, how to start with the harness, and a card for each emulator |
| `/emulators/<emulator>/` | an emulator: its builds, what it is, how to work on it, its results and emuforge |
| `/emulators/<emulator>/docs/` | its documentation, with search |
| `/emulators/<emulator>/compatibility/` | its games, with search |
| `/emulators/<emulator>/compatibility/<id>/` | a game |
| `/emulators/<emulator>/compatibility/problems/` | what stops games |
| `/play/`, `/emulators/<emulator>/play/` | how a person plays their own games on a build, and their agent reports how far each got (the harness's `play`) |

This repository has the organisation's domain, so every other repository's
Pages is under it: `/hub/` is the API, and `/<emulator>-compatibility/` an
emulator's pictures. They are all one origin:
**keep no sign-in or secret in a browser here**, and name no page of this
site like a repository.

- Every page is a file that works without scripts. Only the searches and the
  filters need one. The documentation's fetches `search.json` when it is used.
- Names can come from strangers. All text is escaped, and the pages allow no
  script or picture from elsewhere.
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
  repository. What is the same for all is here: the buttons, how to start with
  the harness, and what emuforge is for. [`tools/builds.sh`](tools/builds.sh) asks GitHub
  for the builds. **Nightly** is the pre-release of the newest commit that has one, and
  **Stable** is the newest version, or grey when there is none. When GitHub cannot
  be asked, the build fails and the published site stays.
- **The site finds new builds and documentation by itself,** on a timer, and no
  repository has to tell it. It is set for every 15 minutes, because GitHub leaves out most
  runs of a timer. `publish.yml` can also be run by hand.
- Nothing here names an emulator. Adding one changes nothing. Its logo and
  icon are `assets/logo/<emulator>-text.svg` and `-icon.svg` in its own
  repository, drawn to PNGs at each build. Its colours are read from
  `-text.svg` ([`src/look.rs`](src/look.rs)), so they change with the logo.
  The SVGs are never published.

```
curl -fsSLo site.json https://emuforge.org/hub/api/v1/site.json
tools/builds.sh site.json builds.json    # gh has to be signed in
tools/logos.sh site.json logos site
tools/docs.sh site.json docs    # or put your own in docs/<emulator>/docs, and any word in docs/<emulator>/commit
cargo run --release -- site.json builds.json logos docs site && cp -r assets site/assets
python3 -m http.server -d site
```

The code is GPL-3.0-or-later (`COPYING`).
