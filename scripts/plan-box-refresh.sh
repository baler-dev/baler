#!/usr/bin/env bash
# Decides whether the {box} bundle on a baler release is out of date.
#
# The release is TAG, or the latest baler release when TAG is empty. Its
# box-source.txt records the commit the bundle was built from. When that differs
# from the commit the {box} source points at now, or there is no box-source.txt
# yet, the bundle is stale. FORCE=true rebuilds it anyway.
#
# Writes tag, repo, ref, sha and stale to $GITHUB_OUTPUT, or to the terminal
# when that is not set. Needs the gh CLI and GITHUB_REPOSITORY.
#
# Usage: scripts/plan-box-refresh.sh

set -euo pipefail

out="${GITHUB_OUTPUT:-/dev/stdout}"
emit() {
    printf '%s=%s\n' "$1" "$2" >> "$out"
}

: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"

tag="${TAG:-}"
if [ -z "$tag" ]; then
    tag="$(gh release view --repo "$GITHUB_REPOSITORY" --json tagName --jq .tagName)"
fi

resolved="$(bash "$(dirname "$0")/resolve-box.sh")"
repo="$(printf '%s\n' "$resolved" | sed -n 's/^repo=//p')"
ref="$(printf '%s\n' "$resolved" | sed -n 's/^ref=//p')"
sha="$(printf '%s\n' "$resolved" | sed -n 's/^sha=//p')"

built="$(gh release download "$tag" --repo "$GITHUB_REPOSITORY" --pattern box-source.txt --output - 2>/dev/null \
    | sed -n 's/^sha=//p' || true)"

if [ "$built" = "$sha" ] && [ "${FORCE:-}" != "true" ]; then
    stale=false
    echo "$tag already has {box} from $repo@$ref ($sha), nothing to do."
else
    stale=true
    echo "$tag has {box} from '${built:-nothing}', and $repo@$ref is at $sha. Rebuilding."
fi

emit tag "$tag"
emit repo "$repo"
emit ref "$ref"
emit sha "$sha"
emit stale "$stale"
