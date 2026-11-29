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
- Nothing here names an emulator. Adding one changes nothing. Its logo is
  `assets/logo/<emulator>-text.svg` in its own repository, drawn to a PNG at
  each build.

```
curl -fsSLo site.json https://emuforge.org/hub/api/v1/site.json
tools/logos.sh site.json site
cargo run --release -- site.json site && cp -r assets site/assets
python3 -m http.server -d site
```

The code is GPL-3.0-or-later (`COPYING`).
