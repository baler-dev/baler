#!/usr/bin/env bash
# Decides whether the {box} archives on a "<version>-box-builds" release are
# out of date. The version is RELEASE_TAG, else the release marked Latest.
#
# Its box-source.txt records the commit the archives were built from. When that
# differs from the commit the {box} source points at now, or there is no
# box-source.txt yet, the archives are stale. FORCE=true rebuilds them anyway.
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

base="${RELEASE_TAG:-}"
if [ -z "$base" ]; then
    base="$(gh api "repos/$GITHUB_REPOSITORY/releases/latest" --jq .tag_name 2>/dev/null || true)"
fi
if [ -z "$base" ]; then
    echo "There is no release yet, so there is nothing to refresh."
    emit stale false
    exit 0
fi
tag="$base-box-builds"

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
