#!/usr/bin/env bash
# Applies the five patches for the default box build, one commit each, in order.
# Run it from the root of the baler repository, on the branch you want them on,
# with the .patch files in the same folder. It stops at the first problem.
#
#   bash apply-box-default.sh

set -euo pipefail

[ -d .git ] || { echo "error: run this from the root of the baler repository" >&2; exit 1; }
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "error: the working tree has changes, commit or stash them first" >&2; exit 1; }
grep -qx '\*.patch' .git/info/exclude 2>/dev/null || echo '*.patch' >> .git/info/exclude

step() {
    file="$1"
    subject="$2"
    body="$3"
    [ -f "$file" ] || { echo "error: $file is not in this folder" >&2; exit 1; }
    git apply --check "$file"
    git apply "$file"
    git add -A
    git commit -q -m "$subject" -m "$body"
    echo "committed: $subject"
}

step 01-reword-the-by-hand-box-install-steps.patch \
    "Reword the by-hand box install steps" \
    "The steps name the box-v<version> release on the releases page, and no longer write out a tag or a version that goes stale with each build."

step 01-read-the-default-box-build-from-the-box-current-release.patch \
    "Read the default box build from the box-current release" \
    "baler box install without --tag no longer has a release name written in it. It reads box-tag.txt on the box-current release, which holds the tag of the build to install, and takes that build. A missing box-current, a missing box-tag.txt or a tag that cannot be one each stop with a message that points to --tag. --tag does not read box-current."

step 02-add-a-workflow-that-moves-the-default-box-build.patch \
    "Add a workflow that moves the default box build" \
    "Promote box takes the version of a build, checks that its release has the bundle, the checksums and the source file, makes the box-current release when it is missing, and replaces box-tag.txt on it. Refresh box still builds any version but never makes it the default. The script is tested offline with a fake gh."

step 03-document-how-the-default-box-build-is-chosen.patch \
    "Document how the default box build is chosen" \
    "Says that box-current names the default build, that Promote box moves it, and that a new build is not used until it is promoted."

step 04-say-where-the-default-box-build-comes-from-in-the-workflow-comments-and-release-notes.patch \
    "Say where the default box build comes from in the workflow comments and release notes" \
    "The comments in Refresh box and the box integration test, and the box section of the release notes, no longer say the build is pinned to a baler version."

echo
git log --oneline origin/main..HEAD
