#!/usr/bin/env bash
# Fetches every emulator's documentation: docs.sh EMULATORS.JSON DOCS
# It is the docs folder of the emulator's own repository, all from one commit:
# DOCS/<emulator>/docs, and the commit in DOCS/<emulator>/commit. An emulator
# without a docs/SUMMARY.md has none. When one cannot be fetched this fails, so
# that the published site stays as it is. Needs git and jq.
set -euo pipefail
json=$1 out=$2
export GIT_TERMINAL_PROMPT=0
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"
list=$(jq -r '.[].emulator | [.id, .source] | @tsv' "$json")
while IFS=$'\t' read -r id source; do
  repo=$work/$id to=$out/$id
  # Only docs is fetched, and a link in it becomes a file.
  git clone -q --depth 1 --filter=blob:none --no-checkout -c core.symlinks=false \
    "https://github.com/$source" "$repo" < /dev/null
  git -C "$repo" sparse-checkout set --no-cone '/docs/' < /dev/null
  git -C "$repo" checkout -q < /dev/null
  rm -rf "$to"
  if [[ -f $repo/docs/SUMMARY.md ]]; then
    mkdir "$to"
    mv "$repo/docs" "$to/docs"
    git -C "$repo" rev-parse --short=12 HEAD > "$to/commit"
    echo "$id: docs at $(cat "$to/commit")"
  else
    echo "$id: no docs/SUMMARY.md"
  fi
done <<< "$list"

# Also fetch the emuforge frontend repository's docs (from git) and showcase
# screenshots (from the latest stable release asset `emuforge-showcase.tar.gz`)
# into DOCS/_frontend/{docs,showcase,commit}. Missing docs/showcase is non-fatal
# so the site builds cleanly before the first stable showcase release lands.
fe_source=${FRONTEND_REPO:-emuforge/frontend}
fe_repo=$work/_frontend
fe_to=$out/_frontend
if git clone -q --depth 1 --filter=blob:none --no-checkout -c core.symlinks=false \
  "https://github.com/$fe_source" "$fe_repo" < /dev/null; then
  git -C "$fe_repo" sparse-checkout set --no-cone '/docs/' < /dev/null
  git -C "$fe_repo" checkout -q < /dev/null
  rm -rf "$fe_to"
  mkdir -p "$fe_to"
  git -C "$fe_repo" rev-parse --short=12 HEAD > "$fe_to/commit"
  if [[ -f $fe_repo/docs/SUMMARY.md ]]; then
    mv "$fe_repo/docs" "$fe_to/docs"
    echo "_frontend: docs at $(cat "$fe_to/commit")"
  else
    echo "_frontend: no docs/SUMMARY.md"
  fi
  if [[ -n ${FRONTEND_SHOWCASE_DIR:-} && -f ${FRONTEND_SHOWCASE_DIR}/manifest.json ]]; then
    cp -r "$FRONTEND_SHOWCASE_DIR" "$fe_to/showcase"
    echo "_frontend: showcase from local $FRONTEND_SHOWCASE_DIR"
  else
    showcase_tgz=$work/emuforge-showcase.tar.gz
    showcase_url="https://github.com/$fe_source/releases/latest/download/emuforge-showcase.tar.gz"
    if curl -fsSL --proto '=https' --retry 3 -o "$showcase_tgz" "$showcase_url"; then
      mkdir -p "$fe_to/showcase"
      tar -xzf "$showcase_tgz" -C "$fe_to/showcase"
      echo "_frontend: showcase from stable release asset"
    else
      echo "_frontend: no emuforge-showcase.tar.gz on latest stable release yet"
    fi
  fi
else
  echo "_frontend: failed to clone $fe_source (continuing without frontend docs/showcase)" >&2
fi

# And emuserver's, into DOCS/_server/{docs,commit,showcase,demo}: its docs as they are now, as
# the emulators' are, with the pictures and the demo of its newest stable release. Before there is one, there is nothing, and the
# site has no Server section. For trying it out, SERVER_DIR is a copy of the repository on this machine,
# and SERVER_SHOWCASE_DIR and SERVER_DEMO_DIR what its tools made.
sv_source=${SERVER_REPO:-emuforge/emuserver}
sv_to=$out/_server
rm -rf "$sv_to"
if [[ -n ${SERVER_DIR:-} ]]; then
  mkdir -p "$sv_to"
  cp -r "$SERVER_DIR/docs" "$sv_to/docs"
  git -C "$SERVER_DIR" rev-parse --short=12 HEAD > "$sv_to/commit"
  cp -r "$SERVER_SHOWCASE_DIR" "$sv_to/showcase"
  cp -r "$SERVER_DEMO_DIR" "$sv_to/demo"
else
  release=https://github.com/$sv_source/releases/latest
  # Without a release, GitHub goes to the list of them, or has no such page. Any other answer stops the
  # site from being published, as the section would be missing from it.
  read -r code at < <(curl -sSLI --proto '=https' --retry 3 -o /dev/null -w '%{http_code} %{url_effective}\n' "$release")
  tag=${at##*/releases/tag/}
  if [[ $code == 200 && $tag =~ ^[0-9]+(\.[0-9]+)+$ ]]; then
    mkdir -p "$sv_to/showcase" "$sv_to/demo"
    for part in showcase demo; do
      curl -fsSL --proto '=https' --retry 3 -o "$work/$part.tar.gz" "https://github.com/$sv_source/releases/download/$tag/emuserver-$part.tar.gz"
      tar -xzf "$work/$part.tar.gz" -C "$sv_to/$part"
    done
    git clone -q --depth 1 -c core.symlinks=false "https://github.com/$sv_source" "$work/_server" < /dev/null
    mv "$work/_server/docs" "$sv_to/docs"
    git -C "$work/_server" rev-parse --short=12 HEAD > "$sv_to/commit"
    echo "_server: $tag"
  elif [[ $code == 200 || $code == 404 ]]; then
    echo "_server: no stable release yet"
  else
    echo "_server: GitHub answered $code" >&2
    exit 1
  fi
fi
# Its logo, drawn as logos.sh does it.
if [[ -d $sv_to/docs ]]; then
  for part in text:384 icon:64; do
    timeout 60 rsvg-convert --height "${part#*:}" --keep-aspect-ratio --format png --output "$sv_to/${part%:*}.png" \
      "${SERVER_DIR:-$work/_server}/assets/logo/emuserver-${part%:*}.svg"
  done
fi
# The guide shows the release's own pictures.
if [[ -d $sv_to/showcase && -d $sv_to/docs/pictures ]]; then
  for picture in "$sv_to"/docs/pictures/*.webp; do
    new=$sv_to/showcase/${picture##*/}
    if [[ -f $new ]]; then cp "$new" "$picture"; fi
  done
fi
