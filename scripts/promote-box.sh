#!/usr/bin/env bash
# Sets the {box} build that `baler box install` takes when no --tag is given.
#
# The default is not kept in baler. It is the file box-tag.txt on a release
# called box-current, and the file holds the tag of a build, box-v<version>.
# This checks that the build is on its release with all three of its files,
# makes the box-current release when it is missing, and replaces box-tag.txt.
# Building a version does not change the default, so run this after the build
# has been tried.
#
# Usage: scripts/promote-box.sh <version>
# Needs the gh CLI and GITHUB_REPOSITORY.

set -euo pipefail

fail() {
    echo "error: $*" >&2
    exit 1
}

[ $# -eq 1 ] || fail "usage: promote-box.sh <version>"
version="$1"
: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"

printf '%s' "$version" | grep -Eq '^[0-9]+([.-][0-9]+)+$' \
    || fail "'$version' is not a version. Use integers joined by '.' or '-', as in DESCRIPTION."

tag="box-v$version"
pointer="box-current"

files="$(gh release view "$tag" --repo "$GITHUB_REPOSITORY" --json assets --jq '.assets[].name' 2>/dev/null)" \
    || fail "$GITHUB_REPOSITORY has no release tagged '$tag'. Run Refresh box for that version first."

for name in box-binaries.tar.gz box-sha256sums.txt box-source.txt; do
    printf '%s\n' "$files" | grep -qx "$name" \
        || fail "$tag has no $name, so it is not a finished build. Run Refresh box again."
done

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
printf '%s\n' "$tag" > "$work/box-tag.txt"

if ! gh release view "$pointer" --repo "$GITHUB_REPOSITORY" >/dev/null 2>&1; then
    gh release create "$pointer" \
        --repo "$GITHUB_REPOSITORY" \
        --target "${GITHUB_SHA:-main}" \
        --title "Default box build" \
        --notes "Says which {box} build baler installs when no tag is given, in box-tag.txt. This is not a {baler} release, so get {baler} from the latest release." \
        --latest=false
fi

gh release upload "$pointer" "$work/box-tag.txt" --repo "$GITHUB_REPOSITORY" --clobber

echo "The default {box} build is now $tag."
