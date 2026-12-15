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
