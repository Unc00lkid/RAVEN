#!/usr/bin/env bash
# Shared ownership checks for RAVEN's installer and uninstaller.
# Manifests are data files only; they are never sourced or evaluated.

raven_manifest_value() {
    local manifest="$1"
    local requested_key="$2"
    local key value

    [[ -f "$manifest" && ! -L "$manifest" ]] || return 1
    while IFS='=' read -r key value; do
        if [[ "$key" == "$requested_key" ]]; then
            printf '%s\n' "$value"
            return 0
        fi
    done <"$manifest"
    return 1
}

raven_manifest_valid() {
    local manifest="$1"
    local marker binary_hash license_hash legacy_link

    marker="$(raven_manifest_value "$manifest" RAVEN_INSTALLATION)" || return 1
    binary_hash="$(raven_manifest_value "$manifest" BINARY_SHA256)" || return 1
    license_hash="$(raven_manifest_value "$manifest" LICENSE_SHA256)" || return 1
    legacy_link="$(raven_manifest_value "$manifest" LEGACY_LINK)" || return 1
    [[ "$marker" == "1" ]]
    [[ "$binary_hash" =~ ^[0-9a-f]{64}$ ]]
    [[ "$license_hash" =~ ^[0-9a-f]{64}$ ]]
    [[ "$legacy_link" == "0" || "$legacy_link" == "1" ]]
}

raven_file_hash() {
    local path="$1"
    local hash remainder

    [[ -f "$path" && ! -L "$path" ]] || return 1
    read -r hash remainder < <(sha256sum -- "$path")
    [[ "$hash" =~ ^[0-9a-f]{64}$ ]] || return 1
    printf '%s\n' "$hash"
}

raven_file_matches_manifest() {
    local path="$1"
    local manifest="$2"
    local key="$3"
    local expected actual

    expected="$(raven_manifest_value "$manifest" "$key")" || return 1
    actual="$(raven_file_hash "$path")" || return 1
    [[ "$actual" == "$expected" ]]
}

raven_target_owned() {
    local binary_path="$1"
    local manifest="$2"

    raven_manifest_valid "$manifest" || return 1
    raven_file_matches_manifest "$binary_path" "$manifest" BINARY_SHA256
}

raven_prepare_installation() {
    local binary_path="$1"
    local license_path="$2"
    local manifest="$3"

    if [[ -e "$manifest" || -L "$manifest" ]] && ! raven_manifest_valid "$manifest"; then
        echo "Error: installation metadata at $manifest is not a valid RAVEN manifest." >&2
        echo "It was left unchanged. Move or remove it deliberately before installing." >&2
        return 1
    fi
    if [[ -e "$binary_path" || -L "$binary_path" ]]; then
        if ! raven_target_owned "$binary_path" "$manifest"; then
            echo "Error: $binary_path already exists and is not confirmed as a previous RAVEN installation." >&2
            echo "It was left unchanged. Install RAVEN under another PATH or remove the conflicting file deliberately." >&2
            return 1
        fi
        echo "Previous RAVEN installation confirmed; the binary can be upgraded safely."
    fi
    if [[ -e "$license_path" || -L "$license_path" ]]; then
        if ! raven_file_matches_manifest "$license_path" "$manifest" LICENSE_SHA256; then
            echo "Error: $license_path already exists and is not confirmed as RAVEN's license file." >&2
            echo "It was left unchanged; installation is aborted." >&2
            return 1
        fi
    fi
}

raven_write_manifest() {
    local binary_path="$1"
    local license_path="$2"
    local manifest="$3"
    local legacy_link="$4"
    local binary_hash license_hash temporary

    binary_hash="$(raven_file_hash "$binary_path")"
    license_hash="$(raven_file_hash "$license_path")"
    install -d -m755 "$(dirname "$manifest")"
    temporary="${manifest}.tmp.$$"
    printf 'RAVEN_INSTALLATION=1\nBINARY_SHA256=%s\nLICENSE_SHA256=%s\nLEGACY_LINK=%s\n' \
        "$binary_hash" "$license_hash" "$legacy_link" >"$temporary"
    chmod 0644 "$temporary"
    mv -f -- "$temporary" "$manifest"
}
