#!/usr/bin/env bash
# Attaches the {box} files to a baler release.
#
# The folder holds one package archive for each R version and platform
# (box_<version>_R<minor>_<os>-<arch>.<ext>, made by build-box.sh) and
# box-source.txt. The archives are packed into one bundle, box-binaries.tar.gz,
# so the release page gets one file instead of one for each archive, and the
# bundle is listed in box-sha256sums.txt.
#
# The release has to exist already. Only box-binaries.tar.gz, box-sha256sums.txt
# and box-source.txt are ever touched, and they replace the ones already there.
# The bundle and its checksum go up first and box-source.txt last, so a run
# that stops half way never looks complete, and the next run starts over.
#
# Usage: scripts/publish-box.sh <tag> <folder-with-the-new-files>
# Needs the gh CLI, tar and GITHUB_REPOSITORY.

set -euo pipefail

fail() {
    echo "error: $*" >&2
    exit 1
}

[ $# -eq 2 ] || fail "usage: publish-box.sh <tag> <folder>"
tag="$1"
dir="$2"
: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"
[ -d "$dir" ] || fail "'$dir' is not a folder"

shopt -s nullglob
archives=()
for file in "$dir"/box_*; do
    case "$file" in
        *.sha256) ;;
        *) archives+=("$(basename "$file")") ;;
    esac
done
[ ${#archives[@]} -gt 0 ] || fail "no box_* archives in '$dir', refusing to publish nothing"
[ -f "$dir/box-source.txt" ] || fail "no box-source.txt in '$dir'"

gh release view "$tag" --repo "$GITHUB_REPOSITORY" >/dev/null 2>&1 \
    || fail "$GITHUB_REPOSITORY has no release tagged '$tag'"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

echo "Packing ${#archives[@]} archives into box-binaries.tar.gz"
tar -czf "$work/box-binaries.tar.gz" -C "$dir" "${archives[@]}"

(
    cd "$work"
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum box-binaries.tar.gz > box-sha256sums.txt
    else
        shasum -a 256 box-binaries.tar.gz > box-sha256sums.txt
    fi
)

echo "Uploading the bundle to $tag"
gh release upload "$tag" "$work/box-binaries.tar.gz" "$work/box-sha256sums.txt" --repo "$GITHUB_REPOSITORY" --clobber
gh release upload "$tag" "$dir/box-source.txt" --repo "$GITHUB_REPOSITORY" --clobber
echo "$tag now has the {box} bundle from $(sed -n 's/^sha=//p' "$dir/box-source.txt")"
