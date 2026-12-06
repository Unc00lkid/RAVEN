#!/usr/bin/env bash
set -euo pipefail

project_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=../scripts/installation-safety.sh
source "${project_dir}/scripts/installation-safety.sh"
test_root="$(mktemp -d "${TMPDIR:-/tmp}/raven-installer-tests.XXXXXX")"
trap 'rm -rf -- "$test_root"' EXIT
fake_bin="${test_root}/fake-bin"
mkdir -p "$fake_bin"
export REAL_INSTALL="$(command -v install)"

cat >"${fake_bin}/cargo" <<'FAKE_CARGO'
#!/usr/bin/env bash
set -euo pipefail
mkdir -p "${CARGO_TARGET_DIR}/release"
printf '#!/bin/sh\n# RAVEN installer fixture version %s\nexit 0\n' \
    "${FAKE_RAVEN_VERSION:-1}" >"${CARGO_TARGET_DIR}/release/raven"
chmod +x "${CARGO_TARGET_DIR}/release/raven"
FAKE_CARGO

cat >"${fake_bin}/install" <<'FAKE_INSTALL'
#!/usr/bin/env bash
set -euo pipefail
count=0
if [[ -f "${TEST_STATE}/install-count" ]]; then
    read -r count <"${TEST_STATE}/install-count"
fi
count=$((count + 1))
printf '%s\n' "$count" >"${TEST_STATE}/install-count"
if [[ "${FAIL_INSTALL_AT:-0}" == "$count" ]]; then
    exit 42
fi
exec "$REAL_INSTALL" "$@"
FAKE_INSTALL
chmod +x "${fake_bin}/cargo" "${fake_bin}/install"

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

pass() {
    printf 'ok - %s\n' "$1"
}

setup_case() {
    local name="$1"
    case_dir="${test_root}/${name}"
    home_dir="${case_dir}/home"
    mkdir -p "${home_dir}/.local/bin" "${case_dir}/state"
    export HOME="$home_dir"
    export PATH="${fake_bin}:${home_dir}/.local/bin:/usr/bin:/bin"
    export CARGO=cargo
    export CARGO_TARGET_DIR="${case_dir}/build"
    export TEST_STATE="${case_dir}/state"
    export FAKE_RAVEN_VERSION=1
    unset FAIL_INSTALL_AT || true
}

install_success() {
    if ! bash "${project_dir}/scripts/install.sh" --user >"${case_dir}/install.log" 2>&1; then
        cat "${case_dir}/install.log" >&2
        fail "installation unexpectedly failed in ${case_dir}"
    fi
}

install_failure() {
    # Fault-injection counters belong to one installation attempt.
    printf '0\n' >"${TEST_STATE}/install-count"
    if bash "${project_dir}/scripts/install.sh" --user >"${case_dir}/install-failure.log" 2>&1; then
        fail "installation unexpectedly succeeded in ${case_dir}"
    fi
}

uninstall_success() {
    if ! bash "${project_dir}/scripts/uninstall.sh" --user >"${case_dir}/uninstall.log" 2>&1; then
        cat "${case_dir}/uninstall.log" >&2
        fail "uninstallation unexpectedly failed in ${case_dir}"
    fi
}

uninstall_failure() {
    if bash "${project_dir}/scripts/uninstall.sh" --user >"${case_dir}/uninstall-failure.log" 2>&1; then
        fail "uninstallation unexpectedly succeeded in ${case_dir}"
    fi
}

binary_path() {
    printf '%s\n' "${HOME}/.local/bin/raven"
}

manifest_path() {
    printf '%s\n' "${HOME}/.local/share/raven/installer-manifest"
}

binary_hash() {
    raven_file_hash "$(binary_path)"
}

manifest_binary_hash() {
    raven_manifest_value "$(manifest_path)" BINARY_SHA256
}

# 1. Clean installation.
setup_case clean
install_success
[[ -x "$(binary_path)" ]] || fail "clean binary missing"
[[ "$(readlink "${HOME}/.local/bin/instl")" == "raven" ]] || fail "clean instl link missing"
raven_manifest_valid "$(manifest_path)" || fail "clean manifest invalid"
[[ "$(binary_hash)" == "$(manifest_binary_hash)" ]] || fail "clean binary hash mismatch"
pass "clean installation"

# 2. Reinstallation over the same confirmed RAVEN version.
install_success
grep -q "Previous RAVEN installation confirmed" "${case_dir}/install.log" \
    || fail "previous installation was not confirmed"
pass "reinstallation over previous RAVEN"

# 3 and 4. Foreign binary is neither overwritten nor removed.
setup_case foreign-binary
printf 'foreign raven\n' >"$(binary_path)"
install_failure
[[ "$(cat "$(binary_path)")" == "foreign raven" ]] || fail "foreign binary was overwritten"
uninstall_failure
[[ "$(cat "$(binary_path)")" == "foreign raven" ]] || fail "foreign binary was removed"
pass "foreign binary install/uninstall refusal"

# 5a. Corrupted manifest blocks both operations without touching the binary.
setup_case corrupt-manifest
install_success
expected_hash="$(binary_hash)"
printf 'not a manifest\n' >"$(manifest_path)"
install_failure
uninstall_failure
[[ "$(binary_hash)" == "$expected_hash" ]] || fail "binary changed with corrupt manifest"
pass "corrupted manifest refusal"

# 5b. A syntactically plausible substituted hash is also rejected.
setup_case substituted-manifest
install_success
expected_hash="$(binary_hash)"
sed -i 's/^BINARY_SHA256=.*/BINARY_SHA256=0000000000000000000000000000000000000000000000000000000000000000/' \
    "$(manifest_path)"
install_failure
uninstall_failure
[[ "$(binary_hash)" == "$expected_hash" ]] || fail "binary changed with substituted manifest"
pass "substituted manifest refusal"

# 6a. Foreign regular-file instl is preserved.
setup_case foreign-inst-file
printf 'foreign instl\n' >"${HOME}/.local/bin/instl"
install_success
uninstall_success
[[ "$(cat "${HOME}/.local/bin/instl")" == "foreign instl" ]] \
    || fail "foreign instl file changed"
pass "foreign instl regular file protection"

# 6b. Foreign symlink instl is preserved.
setup_case foreign-inst-link
ln -s /bin/true "${HOME}/.local/bin/instl"
install_success
uninstall_success
[[ "$(readlink "${HOME}/.local/bin/instl")" == "/bin/true" ]] \
    || fail "foreign instl symlink changed"
pass "foreign instl symlink protection"

# 6c. Even an unconfirmed instl -> raven link is not claimed by RAVEN.
setup_case unconfirmed-raven-link
ln -s raven "${HOME}/.local/bin/instl"
install_success
[[ "$(raven_manifest_value "$(manifest_path)" LEGACY_LINK)" == "0" ]] \
    || fail "unconfirmed link was recorded as owned"
uninstall_success
[[ -L "${HOME}/.local/bin/instl" ]] || fail "unconfirmed raven link was removed"
pass "unconfirmed raven symlink protection"

# 7. Upgrade changes the binary and records its new SHA-256.
setup_case upgrade
export FAKE_RAVEN_VERSION=1
install_success
old_hash="$(binary_hash)"
old_manifest_hash="$(manifest_binary_hash)"
export FAKE_RAVEN_VERSION=2
install_success
new_hash="$(binary_hash)"
[[ "$old_hash" != "$new_hash" ]] || fail "fixture binary did not change"
[[ "$new_hash" == "$(manifest_binary_hash)" ]] || fail "manifest was not updated"
[[ "$old_manifest_hash" != "$(manifest_binary_hash)" ]] || fail "manifest hash stayed stale"
uninstall_success
pass "upgrade updates SHA256 manifest"

# 8a. Failure during a clean installation rolls back every touched file.
for failure_point in 2 3; do
    setup_case "clean-failure-${failure_point}"
    export FAIL_INSTALL_AT="$failure_point"
    install_failure
    [[ ! -e "$(binary_path)" && ! -L "$(binary_path)" ]] \
        || fail "partial binary remained after failure ${failure_point}"
    [[ ! -e "$(manifest_path)" && ! -L "$(manifest_path)" ]] \
        || fail "manifest confirmed failed installation ${failure_point}"
    [[ ! -e "${HOME}/.local/bin/instl" && ! -L "${HOME}/.local/bin/instl" ]] \
        || fail "partial legacy link remained after failure ${failure_point}"
    [[ ! -e "${HOME}/.local/share/licenses/raven/LICENSE" ]] \
        || fail "partial license remained after failure ${failure_point}"
done
pass "clean-install failure rollback"

# 8b. Failure during upgrade restores the old binary and old manifest.
setup_case upgrade-failure
export FAKE_RAVEN_VERSION=1
install_success
old_hash="$(binary_hash)"
old_manifest="$(cat "$(manifest_path)")"
export FAKE_RAVEN_VERSION=2
for failure_point in 2 3; do
    export FAIL_INSTALL_AT="$failure_point"
    install_failure
    [[ "$(binary_hash)" == "$old_hash" ]] || fail "old binary was not restored"
    [[ "$(cat "$(manifest_path)")" == "$old_manifest" ]] || fail "old manifest was not restored"
    [[ "$(readlink "${HOME}/.local/bin/instl")" == "raven" ]] || fail "old link was not preserved"
done
unset FAIL_INSTALL_AT
uninstall_success
pass "failed upgrade rollback"

# Existing PATH warning behavior remains transactional and uninstallable.
setup_case missing-path
export PATH="${fake_bin}:/usr/bin:/bin"
install_failure
[[ -x "$(binary_path)" ]] || fail "PATH failure rolled back a complete installation"
raven_manifest_valid "$(manifest_path)" || fail "PATH failure left invalid manifest"
uninstall_success
pass "PATH warning does not corrupt installation"

# PKGBUILD does not package a conflicting instl path; its scriptlet checks first.
grep -q '^install=raven.install$' "${project_dir}/PKGBUILD" \
    || fail "PKGBUILD install scriptlet is not registered"
if grep -q 'ln -s raven "\${pkgdir}/usr/bin/instl"' "${project_dir}/PKGBUILD"; then
    fail "PKGBUILD still packages a conflicting instl symlink"
fi
grep -q '\[ ! -e /usr/bin/instl \].*\[ ! -L /usr/bin/instl \]' \
    "${project_dir}/raven.install" || fail "PKGBUILD scriptlet does not check instl"
pass "PKGBUILD legacy link conflict avoidance"

printf 'All installer safety tests passed.\n'
