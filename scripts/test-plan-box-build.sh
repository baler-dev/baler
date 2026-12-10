#!/bin/bash
# Offline test for scripts/plan-box-build.sh. A fake `gh` goes first on PATH, so
# no request leaves the machine. The {box} commit is given as a full hash, so
# resolve-box.sh does not look anything up either.
#
#   bash scripts/test-plan-box-build.sh

set -u

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
plan="$script_dir/plan-box-build.sh"

root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
mkdir "$root/bin"

cat > "$root/bin/gh" <<'GH'
#!/bin/bash
# What the fake serves is set by these variables:
#   FAKE_DESCRIPTION  the DESCRIPTION file of {box}
#   FAKE_RELEASE      "yes" when the release exists
#   FAKE_SOURCE_SHA   the sha in box-source.txt on it, empty for none
case "$1" in
    api)
        printf '%b' "$FAKE_DESCRIPTION"
        ;;
    release)
        case "$2" in
            view) [ "$FAKE_RELEASE" = "yes" ] ;;
            download)
                [ -n "$FAKE_SOURCE_SHA" ] || exit 1
                printf 'repo=joshuamarie/box\nref=main\nsha=%s\n' "$FAKE_SOURCE_SHA"
                ;;
        esac
        ;;
esac
GH
chmod +x "$root/bin/gh"

sha=$(printf 'a%.0s' $(seq 1 40))
other=$(printf 'b%.0s' $(seq 1 40))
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

# plan <description> <release exists> <sha in box-source.txt> [force]
plan() {
    : > "$root/out"
    PATH="$root/bin:$PATH" GITHUB_OUTPUT="$root/out" GITHUB_REPOSITORY=baler-dev/baler \
        BOX_REPO=joshuamarie/box BOX_REF="$sha" FORCE="${4:-}" \
        FAKE_DESCRIPTION="$1" FAKE_RELEASE="$2" FAKE_SOURCE_SHA="$3" \
        bash "$plan" > "$root/log" 2>&1
}

value() {
    sed -n "s/^$1=//p" "$root/out"
}

check() {
    # check <name> <key> <expected>
    local got
    got=$(value "$2")
    if [ "$got" = "$3" ]; then
        pass "$1"
    else
        fail "$1" "$2 was '$got', expected '$3'"
    fi
}

plan "Package: box\nVersion: 1.2.3.261119\n" no ""
check "a version with no release is built" stale true
check "its tag is box-v and the version" tag box-v1.2.3.261119
check "the version is passed on" version 1.2.3.261119
check "the commit is passed on" sha "$sha"

plan "Package: box\nVersion: 1.2.3.261119.2\n" no ""
check "a fifth part in the version is kept" tag box-v1.2.3.261119.2

plan "Package: box\nVersion: 1.2.3.261119\n" yes "$other"
check "a built version is left alone even when the commit moved on" stale false

plan "Package: box\nVersion: 1.2.3.261119\n" yes ""
check "a release with no box-source.txt is built again" stale true

plan "Package: box\nVersion: 1.2.3.261119\n" yes "$sha" true
check "force builds a version that is built already" stale true

plan "Package: box\r\nVersion: 1.2.3.261119\r\n" no ""
check "a DESCRIPTION with CRLF line endings is read" tag box-v1.2.3.261119

plan "Package: box\nVersion: 1.2.3.261119x\n" no ""
if [ $? -ne 0 ] && grep -q "not a version R accepts" "$root/log"; then
    pass "a letter in the version is refused"
else
    fail "a letter in the version is refused" "$(cat "$root/log")"
fi

plan "Package: box\n" no ""
if [ $? -ne 0 ]; then
    pass "a DESCRIPTION without a version is refused"
else
    fail "a DESCRIPTION without a version is refused"
fi

echo
echo "$passed passed, $failed failed"
[ "$failed" -eq 0 ]
