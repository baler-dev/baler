#!/usr/bin/env bash
# Replaces the {box} files on a release with the ones in a folder.
#
# The folder holds one package archive for each R version and platform
# (box_<version>_R<minor>_<os>-<arch>.<ext>, made by build-box.sh) and
# box-source.txt. The archives are packed into one bundle for each platform,
# box-<os>-<arch>.tar.gz, so the release page stays short, and the bundles are
# listed in box-sha256sums.txt.
#
# The release is created when it does not exist yet. Only files whose names
# start with box- or box_ are ever touched. The new bundles and their checksums
# go up first, then the old files that are not in the new set are removed, and
# box-source.txt goes up last. A run that stops half way therefore never looks
# up to date, and the next run starts over.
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

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# box_<version>_R<minor>_<os>-<arch>.<ext> belongs to the platform <os>-<arch>.
declare -A platform_of
for name in "${archives[@]}"; do
    [[ "$name" =~ _R[0-9]+\.[0-9]+_([a-z]+-[a-z0-9_]+)\.(tar\.gz|tgz|zip)$ ]] \
        || fail "'$name' is not named box_<version>_R<minor>_<os>-<arch>.<ext>"
    platform_of["$name"]="${BASH_REMATCH[1]}"
done

platforms="$(printf '%s\n' "${platform_of[@]}" | sort -u)"
for platform in $platforms; do
    members=()
    for name in "${archives[@]}"; do
        [ "${platform_of[$name]}" = "$platform" ] && members+=("$name")
    done
    echo "Packing ${#members[@]} archives into box-$platform.tar.gz"
    tar -czf "$work/box-$platform.tar.gz" -C "$dir" "${members[@]}"
done

(
    cd "$work"
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum box-*.tar.gz > box-sha256sums.txt
    else
        shasum -a 256 box-*.tar.gz > box-sha256sums.txt
    fi
)

if ! gh release view "$tag" --repo "$GITHUB_REPOSITORY" >/dev/null 2>&1; then
    echo "Creating the $tag release"
    gh release create "$tag" --repo "$GITHUB_REPOSITORY" --prerelease --latest=false \
        --title "{box} builds" \
        --notes "Pre-built binaries of the patched {box}, one bundle for each platform. Run \`baler box install\` to get the build that matches your R version and platform. These files are replaced whenever they are rebuilt."
fi

bundles=("$work"/box-*.tar.gz)
echo "Uploading ${#bundles[@]} bundles to $tag"
gh release upload "$tag" "${bundles[@]}" "$work/box-sha256sums.txt" --repo "$GITHUB_REPOSITORY" --clobber

keep="$(for file in "${bundles[@]}" "$work/box-sha256sums.txt" "$dir/box-source.txt"; do basename "$file"; done)"
gh release view "$tag" --repo "$GITHUB_REPOSITORY" --json assets --jq '.assets[].name' | while read -r name; do
    case "$name" in
        box_* | box-*) ;;
        *) continue ;;
    esac
    if ! printf '%s\n' "$keep" | grep -qxF "$name"; then
        echo "Removing $name"
        gh release delete-asset "$tag" "$name" --repo "$GITHUB_REPOSITORY" --yes
    fi
done

gh release upload "$tag" "$dir/box-source.txt" --repo "$GITHUB_REPOSITORY" --clobber
echo "$tag now has the {box} bundles from $(sed -n 's/^sha=//p' "$dir/box-source.txt")"
