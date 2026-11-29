#!/usr/bin/env bash
# Fetches every emulator's logo: logos.sh SITE.JSON LOGOS SITE
# It is assets/logo/<emulator>-text.svg and -icon.svg in the emulator's own
# repository, so there is one copy to change. Both are drawn to a PNG in
# SITE/logos: an SVG can hold a script, and this origin is shared. The SVG of
# the name is kept in LOGOS, which is not published, and the site reads the
# emulator's colours from it. An emulator without a logo has its name in text
# and emuforge's colours. Needs curl, jq and rsvg-convert.
set -euo pipefail
json=$1 svgs=$2 out=$3/logos
mkdir -p "$svgs" "$out"
jq -r '.[].summary.emulator | [.id, .source] | @tsv' "$json" | while IFS=$'\t' read -r id source; do
  # The part of the name, the PNG's name and its height.
  while read -r part png height; do
    svg=$svgs/$id-$part.svg
    url="https://raw.githubusercontent.com/$source/HEAD/assets/logo/$id-$part.svg"
    if curl -fsSL --proto '=https' --retry 3 --max-filesize 1000000 -o "$svg" "$url"; then
      timeout 60 rsvg-convert --height "$height" --keep-aspect-ratio --format png --output "$out/$png.png" "$svg"
      echo "$id: $part"
    else
      rm -f "$svg"
      echo "$id: no $part at $url"
    fi
  done <<< "text $id 384
icon $id-icon 64"
done
