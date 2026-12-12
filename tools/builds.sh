#!/usr/bin/env bash
# Finds every emulator's newest builds, plus the emuforge frontend's builds and bundled cores:
#   builds.sh EMULATORS.JSON BUILDS.JSON
# "nightly" is the pre-release of the newest commit that has one, and "stable" the newest version, or
# null. They are in the order of their commits: a build that was run again later is not newer. When
# GitHub cannot be asked this fails, so that the published site stays as it is. Needs gh and jq.
set -euo pipefail
json=$1 out=$2
# shellcheck disable=SC2016 # the query has variables of its own
query='query($owner: String!, $name: String!) {
  repository(owner: $owner, name: $name) {
    latestRelease { ...build }
    releases(first: 50, orderBy: {field: CREATED_AT, direction: DESC}) { nodes { ...build } }
  }
}
fragment build on Release {
  tagName createdAt isPrerelease isDraft releaseAssets(first: 100) { nodes { name } }
}'
# shellcheck disable=SC2016 # the query has variables of its own
cores_query='query($owner: String!, $name: String!, $expr: String!) {
  repository(owner: $owner, name: $name) {
    object(expression: $expr) { ... on Blob { text } }
  }
}'

fetch_cores() {
  local owner=$1 repo=$2 tag=$3
  if [[ -z $tag || $tag == null ]]; then
    printf '[]\n'
    return
  fi
  gh api graphql -f query="$cores_query" -f owner="$owner" -f name="$repo" -f expr="${tag}:cores" < /dev/null |
    jq -c '[(.data.repository.object.text // "") | split("\n")[] | sub("#.*"; "") | gsub("^\\s+|\\s+$"; "") | select(length > 0) | split(" ")[0] | select(. != "forge")]'
}

list=$(jq -r '.[].emulator | [.id, .source] | @tsv' "$json")
owner=$(jq -r '.[0].emulator.source // "emuforge/frontend"' "$json")
owner=${owner%%/*}

{
  while IFS=$'\t' read -r id source; do
    [[ -n $id ]] || continue
    gh api graphql -f query="$query" -f owner="${source%%/*}" -f name="${source#*/}" < /dev/null |
      jq -c --arg id "$id" 'def build: select(.) | {tag: .tagName, date: .createdAt[:10], files: [.releaseAssets.nodes[].name]};
        .data.repository | {($id): {
          nightly: (first(.releases.nodes[] | select(.isPrerelease and (.isDraft | not)) | build | select(.files != [])) // null),
          stable: ((.latestRelease | build) // null)}}'
  done <<< "$list"

  # Also fetch the frontend project's builds and which emulator cores each build bundles.
  frontend_raw=$(gh api graphql -f query="$query" -f owner="$owner" -f name="frontend" < /dev/null)
  frontend_builds=$(jq -c 'def build: select(.) | {tag: .tagName, date: .createdAt[:10], files: [.releaseAssets.nodes[].name]};
    .data.repository | if . == null then null else {
      nightly: (first(.releases.nodes[] | select(.isPrerelease and (.isDraft | not)) | build | select(.files != [])) // null),
      stable: ((.latestRelease | build) // null)
    } end' <<< "$frontend_raw")
  if [[ $frontend_builds != null ]]; then
    nightly_tag=$(jq -r '.nightly.tag // empty' <<< "$frontend_builds")
    stable_tag=$(jq -r '.stable.tag // empty' <<< "$frontend_builds")
    nightly_cores=$(fetch_cores "$owner" frontend "$nightly_tag")
    stable_cores=$(fetch_cores "$owner" frontend "$stable_tag")
    jq -cn --arg source "$owner/frontend" \
      --argjson fb "$frontend_builds" \
      --argjson nc "$nightly_cores" \
      --argjson sc "$stable_cores" \
      '{_frontend: {
        source: $source,
        nightly: (if $fb.nightly == null then null else ($fb.nightly + {cores: $nc}) end),
        stable: (if $fb.stable == null then null else ($fb.stable + {cores: $sc}) end)
      }}'
  fi
} | jq -s 'add // {}' > "$out"

jq -r 'to_entries[] | "\(.key): nightly \(.value.nightly.tag), stable \(.value.stable.tag)"' "$out"
