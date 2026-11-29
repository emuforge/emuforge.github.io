#!/usr/bin/env bash
# Fetches every emulator's logo: logos.sh SITE.JSON SITE
# It is assets/logo/<emulator>-text.svg in the emulator's own repository, so
# there is one copy to change. It is drawn to a PNG: an SVG can hold a
# script, and this origin is shared. An emulator without one has its name
# in text. Needs curl, jq and rsvg-convert.
set -euo pipefail
json=$1 out=$2/logos
mkdir -p "$out"
jq -r '.[].summary.emulator | [.id, .source] | @tsv' "$json" | while IFS=$'\t' read -r id source; do
  svg=$(mktemp --suffix=.svg)
  url="https://raw.githubusercontent.com/$source/HEAD/assets/logo/$id-text.svg"
  if curl -fsSL --proto '=https' --retry 3 --max-filesize 1000000 -o "$svg" "$url"; then
    timeout 60 rsvg-convert --height 192 --keep-aspect-ratio --format png --output "$out/$id.png" "$svg"
    echo "$id: logo"
  else
    echo "$id: no logo at $url"
  fi
done
