#!/usr/bin/env bash
# Finds every emulator's newest builds: builds.sh SITE.JSON BUILDS.JSON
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
  tagName createdAt isPrerelease isDraft releaseAssets(first: 50) { nodes { name } }
}'
list=$(jq -r '.[].summary.emulator | [.id, .source] | @tsv' "$json")
while IFS=$'\t' read -r id source; do
  gh api graphql -f query="$query" -f owner="${source%%/*}" -f name="${source#*/}" < /dev/null |
    jq -c --arg id "$id" 'def build: select(.) | {tag: .tagName, date: .createdAt[:10], files: [.releaseAssets.nodes[].name]};
      .data.repository | {($id): {
        nightly: (first(.releases.nodes[] | select(.isPrerelease and (.isDraft | not)) | build | select(.files != [])) // null),
        stable: ((.latestRelease | build) // null)}}'
done <<< "$list" | jq -s 'add // {}' > "$out"
jq -r 'to_entries[] | "\(.key): nightly \(.value.nightly.tag), stable \(.value.stable.tag)"' "$out"
