# emuforge.org

Makes <https://emuforge.org> from the [hub](https://github.com/emuforge/hub)'s
`site.json`. How it fits with the other repositories is in
[forge](https://github.com/emuforge/forge#how-it-fits-together).

| Address | What |
|---|---|
| `/` | the emulators |
| `/emulators/<emulator>/` | an emulator |
| `/emulators/<emulator>/compatibility/` | its games, with search |
| `/emulators/<emulator>/compatibility/<id>/` | a game |
| `/emulators/<emulator>/compatibility/problems/` | what stops games |

This repository has the organisation's domain, so every other repository's
Pages is under it: `/<emulator>/` is an emulator's documentation, `/hub/` the
API, and `/<emulator>-compatibility/` its pictures. They are all one origin:
**keep no sign-in or secret in a browser here**, and name no page of this
site like a repository.

- Every page is a file that works without scripts. Only the search and the
  filters need one.
- Names can come from strangers. All text is escaped, and the pages allow no
  script or picture from elsewhere.
- **An emulator's pages are its own site,** and not emuforge's with another
  name. Its logo comes first, and its icon, titles and colours are its own.
  All of them have the same header, with emuforge's logo at the top right as
  the link back. The rule is in the harness
  ([logos](https://github.com/emuforge/harness/blob/main/guides/logos.md#its-pages)).
- Nothing here names an emulator. Adding one changes nothing. Its logo and
  icon are `assets/logo/<emulator>-text.svg` and `-icon.svg` in its own
  repository, drawn to PNGs at each build. Its colours are read from
  `-text.svg` ([`src/look.rs`](src/look.rs)), so they change with the logo.
  The SVGs are never published.

```
curl -fsSLo site.json https://emuforge.org/hub/api/v1/site.json
tools/logos.sh site.json logos site
cargo run --release -- site.json logos site && cp -r assets site/assets
python3 -m http.server -d site
```

The code is GPL-3.0-or-later (`COPYING`).
