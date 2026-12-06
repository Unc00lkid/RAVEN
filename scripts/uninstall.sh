#!/usr/bin/env bash
set -euo pipefail

mode="user"
if [[ $# -gt 1 ]]; then
    echo "Usage: $0 [--user|--system]" >&2
    exit 2
fi
if [[ $# -eq 1 ]]; then
    case "$1" in
        --user|--system) mode="${1#--}" ;;
        *) echo "Usage: $0 [--user|--system]" >&2; exit 2 ;;
    esac
fi

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=installation-safety.sh
source "${script_dir}/installation-safety.sh"

remove_owned_legacy_link() {
    local binary_path="$1"
    local legacy_path="$2"
    local manifest="$3"
    local current_target

    [[ "$(raven_manifest_value "$manifest" LEGACY_LINK)" == "1" ]] || return 0
    if [[ -L "$legacy_path" ]]; then
        current_target="$(readlink "$legacy_path")"
        case "$current_target" in
            raven|"$binary_path")
                rm -f -- "$legacy_path"
                echo "Removed compatibility link $legacy_path"
                ;;
            *)
                echo "Left unrelated link unchanged: $legacy_path" >&2
                ;;
        esac
    elif [[ -e "$legacy_path" ]]; then
        echo "Left existing non-symlink file unchanged: $legacy_path" >&2
    fi
}

if [[ "$mode" == "system" ]]; then
    if (( EUID != 0 )); then
        echo "System uninstallation must be run by root." >&2
        exit 1
    fi
    binary_path="/usr/bin/raven"
    license_path="/usr/share/licenses/raven/LICENSE"
    manifest="/usr/share/raven/installer-manifest"
else
    binary_path="${HOME}/.local/bin/raven"
    license_path="${HOME}/.local/share/licenses/raven/LICENSE"
    manifest="${HOME}/.local/share/raven/installer-manifest"
fi

if [[ -e "$binary_path" || -L "$binary_path" ]]; then
    if ! raven_target_owned "$binary_path" "$manifest"; then
        echo "Error: $binary_path is not confirmed as belonging to RAVEN." >&2
        echo "Nothing was removed. Only an installation with a matching RAVEN manifest can be uninstalled." >&2
        exit 1
    fi
elif [[ ! -e "$manifest" && ! -L "$manifest" ]]; then
    echo "No confirmed RAVEN installation was found; nothing was removed."
    exit 0
fi

if [[ -e "$manifest" || -L "$manifest" ]] && ! raven_manifest_valid "$manifest"; then
    echo "Error: $manifest is not a valid RAVEN manifest; nothing was removed." >&2
    exit 1
fi

if [[ -e "$binary_path" || -L "$binary_path" ]]; then
    rm -f -- "$binary_path"
    echo "Removed $binary_path"
fi

if [[ -e "$license_path" || -L "$license_path" ]]; then
    if raven_file_matches_manifest "$license_path" "$manifest" LICENSE_SHA256; then
        rm -f -- "$license_path"
        echo "Removed $license_path"
    else
        echo "Warning: unconfirmed license file was left unchanged: $license_path" >&2
    fi
fi

remove_owned_legacy_link "$binary_path" "${binary_path%/*}/instl" "$manifest"
rm -f -- "$manifest"
