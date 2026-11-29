#!/usr/bin/env bash
# Fetches every emulator's documentation: docs.sh SITE.JSON DOCS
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
list=$(jq -r '.[].summary.emulator | [.id, .source] | @tsv' "$json")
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
