#!/bin/bash
# Offline test for scripts/promote-box.sh. A fake `gh` goes first on PATH, so no
# request leaves the machine.
#
#   bash scripts/test-promote-box.sh

set -u

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
promote="$script_dir/promote-box.sh"

root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
mkdir "$root/bin"

cat > "$root/bin/gh" <<'GH'
#!/bin/bash
# What the fake serves is set by these variables:
#   FAKE_TAGS    the tags that have a release, one on each line
#   FAKE_ASSETS  the files on the box-v releases, one on each line
# What it is asked is written to $FAKE_LOG, and an uploaded file is kept in
# $FAKE_UPLOADED.
echo "$*" >> "$FAKE_LOG"
case "$1 $2" in
    "release view")
        printf '%s\n' "$FAKE_TAGS" | grep -qx "$3" || exit 1
        case "$*" in
            *--json*) printf '%s\n' "$FAKE_ASSETS" ;;
        esac
        ;;
    "release create") ;;
    "release upload") cp "$4" "$FAKE_UPLOADED" ;;
esac
GH
chmod +x "$root/bin/gh"

all_files=$(printf 'box-binaries.tar.gz\nbox-sha256sums.txt\nbox-source.txt')
passed=0
failed=0

pass() {
    passed=$((passed + 1))
    echo "ok   - $1"
}

fail() {
    failed=$((failed + 1))
    echo "FAIL - $1"
    if [ -n "${2:-}" ]; then
        echo "       $2"
    fi
}

# run <version> <tags that have a release> <files on the build>
run() {
    : > "$root/log"
    rm -f "$root/uploaded"
    out=$(PATH="$root/bin:$PATH" GITHUB_REPOSITORY=baler-dev/baler \
        FAKE_LOG="$root/log" FAKE_UPLOADED="$root/uploaded" \
        FAKE_TAGS="$2" FAKE_ASSETS="$3" \
        bash "$promote" "$1" 2>&1)
    code=$?
}

run 1.2.3 "box-v1.2.3" "$all_files"
if [ $code -eq 0 ] && [ "$(cat "$root/uploaded")" = "box-v1.2.3" ]; then
    pass "a finished build is made the default"
else
    fail "a finished build is made the default" "code=$code out=$out"
fi

if grep -q "^release create box-current" "$root/log"; then
    pass "box-current is made when it is missing"
else
    fail "box-current is made when it is missing" "$(cat "$root/log")"
fi

run 1.2.3.261119.1 "$(printf 'box-v1.2.3.261119.1\nbox-current')" "$all_files"
if [ $code -eq 0 ] && [ "$(cat "$root/uploaded")" = "box-v1.2.3.261119.1" ]; then
    pass "a version with a fifth part is kept as it is"
else
    fail "a version with a fifth part is kept as it is" "code=$code out=$out"
fi

if ! grep -q "release create" "$root/log" && grep -q -- "--clobber" "$root/log"; then
    pass "an existing box-current is replaced, not made again"
else
    fail "an existing box-current is replaced, not made again" "$(cat "$root/log")"
fi

run 1.2.3 "box-current" "$all_files"
if [ $code -ne 0 ] && echo "$out" | grep -q "Refresh box" && [ ! -e "$root/uploaded" ]; then
    pass "a version with no release is refused and points to Refresh box"
else
    fail "a version with no release is refused and points to Refresh box" "code=$code out=$out"
fi

run 1.2.3 "box-v1.2.3" "$(printf 'box-binaries.tar.gz\nbox-source.txt')"
if [ $code -ne 0 ] && echo "$out" | grep -q "box-sha256sums.txt" && [ ! -e "$root/uploaded" ]; then
    pass "a build with a file missing is refused and the file is named"
else
    fail "a build with a file missing is refused and the file is named" "code=$code out=$out"
fi

for bad in "v1.2.3" "1.2.x" "1" "1..2" "1.2.3 4" ""; do
    run "$bad" "box-v$bad" "$all_files"
    if [ $code -ne 0 ] && [ ! -e "$root/uploaded" ]; then
        pass "'$bad' is not a version"
    else
        fail "'$bad' is not a version" "code=$code out=$out"
    fi
done

echo
echo "$passed passed, $failed failed"
[ "$failed" -eq 0 ]
