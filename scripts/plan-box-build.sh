#!/usr/bin/env bash
# Decides whether the {box} build for the fork's current version exists yet.
#
# The builds of a version live on their own release, box-v<version>, where the
# version is the Version in the DESCRIPTION of the {box} source. A new version
# means a new release. The same version with new commits does not, so bump
# the version to ship a change. FORCE=true rebuilds anyway, for example to add
# a newer R version, and replaces the files on the existing release.
#
# A release that has no box-source.txt is a build that stopped half way, since
# publish-box.sh uploads that file last, so it counts as missing.
#
# Writes tag, version, repo, ref, sha and stale to $GITHUB_OUTPUT, or to the
# terminal when that is not set. Needs the gh CLI and GITHUB_REPOSITORY.
#
# Usage: scripts/plan-box-build.sh

set -euo pipefail

fail() {
    echo "error: $*" >&2
    exit 1
}

out="${GITHUB_OUTPUT:-/dev/stdout}"
emit() {
    printf '%s=%s\n' "$1" "$2" >> "$out"
}

: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"

resolved="$(bash "$(dirname "$0")/resolve-box.sh")"
repo="$(printf '%s\n' "$resolved" | sed -n 's/^repo=//p')"
ref="$(printf '%s\n' "$resolved" | sed -n 's/^ref=//p')"
sha="$(printf '%s\n' "$resolved" | sed -n 's/^sha=//p')"

description="$(gh api -H "Accept: application/vnd.github.raw" "repos/$repo/contents/DESCRIPTION?ref=$sha")" \
    || fail "could not read DESCRIPTION of $repo at $sha"
version="$(printf '%s\n' "$description" | sed -n 's/^Version:[[:space:]]*//p' | head -n 1 | tr -d '[:space:]')"
# R accepts integers joined by . or -, so a letter in a version is an error.
[[ "$version" =~ ^[0-9]+([.-][0-9]+)+$ ]] || fail "'$version' is not a version R accepts, in DESCRIPTION of $repo at $sha"

tag="box-v$version"

built=""
if gh release view "$tag" --repo "$GITHUB_REPOSITORY" >/dev/null 2>&1; then
    built="$(gh release download "$tag" --repo "$GITHUB_REPOSITORY" --pattern box-source.txt --output - 2>/dev/null \
        | sed -n 's/^sha=//p' || true)"
fi

if [ "${FORCE:-}" = "true" ]; then
    stale=true
    echo "Rebuilding $tag from $repo@$ref ($sha), as asked."
elif [ -n "$built" ]; then
    stale=false
    echo "$tag is already built from $built, nothing to do."
else
    stale=true
    echo "$tag has no complete build. Building it from $repo@$ref ($sha)."
fi

emit tag "$tag"
emit version "$version"
emit repo "$repo"
emit ref "$ref"
emit sha "$sha"
emit stale "$stale"
