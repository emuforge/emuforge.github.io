#!/usr/bin/env bash
# Fetches every emulator's newest WebAssembly core for the in-browser demo:
#   wasm.sh EMULATORS.JSON BUILDS.JSON SITE
# For each emulator whose newest release (stable when present, else nightly) has
# a *-wasm32.zip asset, extracts <id>.wasm and <id>.json into SITE/wasm/<id>/.
# Emulators without a wasm32 build are skipped. When a listed wasm32 asset
# cannot be fetched or extracted, this fails so the published site stays intact.
# Needs curl, jq and python3.
set -euo pipefail
emulators=$1 builds=$2 out=$3/wasm
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"

jq -r --slurpfile b "$builds" '
  .[].emulator | .id as $id | .source as $src |
  ($b[0][$id] // {}) as $eb |
  ([
    ($eb.stable // empty | select((.files // []) | any(endswith("-wasm32.zip")))),
    ($eb.nightly // empty | select((.files // []) | any(endswith("-wasm32.zip"))))
  ] | first // null) as $rel |
  if $rel == null then
    [$id, $src, "", ""]
  else
    [$id, $src, $rel.tag, ($rel.files | map(select(endswith("-wasm32.zip"))) | first)]
  end | @tsv
' "$emulators" | while IFS=$'\t' read -r id source tag file; do
  [[ -n $id ]] || continue
  if [[ -z $tag || -z $file ]]; then
    echo "$id: no wasm32 build"
    continue
  fi
  if [[ ! $id =~ ^[a-z][a-z0-9]{1,30}$ ]]; then
    echo "wasm.sh: unsafe emulator id '$id'" >&2
    exit 1
  fi
  zip=$work/$id.zip
  url="https://github.com/$source/releases/download/$tag/$file"
  curl -fsSL --proto '=https' --retry 3 --max-filesize 52428800 -o "$zip" "$url"
  dest=$out/$id
  rm -rf "$dest"
  mkdir -p "$dest"
  python3 - "$zip" "$dest" "$id" <<'PY'
import json, pathlib, sys, zipfile

zip_path, dest_dir, emu_id = sys.argv[1], pathlib.Path(sys.argv[2]), sys.argv[3]
wasm_name = f"{emu_id}.wasm"
json_name = f"{emu_id}.json"

with zipfile.ZipFile(zip_path) as zf:
    names = set(zf.namelist())
    if wasm_name not in names or json_name not in names:
        sys.exit(f"wasm.sh: {zip_path} is missing {wasm_name} or {json_name}")
    wasm_bytes = zf.read(wasm_name)
    if not wasm_bytes.startswith(b"\x00asm"):
        sys.exit(f"wasm.sh: {wasm_name} is not a WebAssembly module")
    meta_bytes = zf.read(json_name)
    json.loads(meta_bytes.decode("utf-8"))
    (dest_dir / wasm_name).write_bytes(wasm_bytes)
    (dest_dir / json_name).write_bytes(meta_bytes)
PY
  size=$(wc -c < "$dest/$id.wasm")
  echo "$id: wasm at $tag ($size bytes)"
done
