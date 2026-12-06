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

cargo_command="${CARGO:-cargo}"
if ! command -v "$cargo_command" >/dev/null 2>&1; then
    echo "Rust and Cargo are required to build RAVEN." >&2
    echo "On Arch Linux, install them with: sudo pacman -S rust cargo" >&2
    exit 1
fi

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=installation-safety.sh
source "${script_dir}/installation-safety.sh"
project_dir="$(cd -- "${script_dir}/.." && pwd)"
cd "$project_dir"
"$cargo_command" build --release --locked
if [[ -n "${CARGO_TARGET_DIR:-}" ]]; then
    if [[ "$CARGO_TARGET_DIR" == /* ]]; then
        target_dir="$CARGO_TARGET_DIR"
    else
        target_dir="${project_dir}/${CARGO_TARGET_DIR}"
    fi
else
    target_dir="${project_dir}/target"
fi
binary_source="${target_dir}/release/raven"
if [[ ! -f "$binary_source" ]]; then
    echo "Error: Cargo completed without producing $binary_source" >&2
    exit 1
fi

transaction_directory=""
transaction_ready=0
declare -a transaction_paths=()
declare -a transaction_existed=()

rollback_installation() {
    local status=$?
    local index path
    set +e
    trap - EXIT
    if [[ "$transaction_ready" == "1" ]]; then
        for index in "${!transaction_paths[@]}"; do
            path="${transaction_paths[$index]}"
            rm -f -- "$path"
            if [[ "${transaction_existed[$index]}" == "1" ]]; then
                cp -a -- "${transaction_directory}/${index}" "$path"
            fi
        done
    fi
    if [[ -n "$transaction_directory" ]]; then
        rm -rf -- "$transaction_directory"
    fi
    echo "Installation failed; all touched files were rolled back." >&2
    exit "$status"
}

begin_installation_transaction() {
    local index=0 path
    transaction_directory="$(mktemp -d "${TMPDIR:-/tmp}/raven-install-backup.XXXXXX")"
    transaction_paths=("$@")
    trap rollback_installation EXIT
    for path in "${transaction_paths[@]}"; do
        if [[ -e "$path" || -L "$path" ]]; then
            transaction_existed+=("1")
            cp -a -- "$path" "${transaction_directory}/${index}"
        else
            transaction_existed+=("0")
        fi
        index=$((index + 1))
    done
    transaction_ready=1
}

finish_installation_transaction() {
    trap - EXIT
    rm -rf -- "$transaction_directory"
    transaction_directory=""
}

create_legacy_link() {
    local binary_path="$1"
    local legacy_path="$2"
    local manifest="$3"
    local current_target

    legacy_link_owned=0
    if [[ -L "$legacy_path" ]]; then
        current_target="$(readlink "$legacy_path")"
        case "$current_target" in
            raven|"$binary_path")
                if raven_manifest_valid "$manifest" \
                    && [[ "$(raven_manifest_value "$manifest" LEGACY_LINK)" == "1" ]]; then
                    legacy_link_owned=1
                    echo "Compatibility link preserved: $legacy_path -> $current_target"
                else
                    echo "Warning: unconfirmed link $legacy_path was left unchanged." >&2
                fi
                ;;
            *)
                echo "Warning: $legacy_path points to another program and was left unchanged." >&2
                ;;
        esac
    elif [[ -e "$legacy_path" ]]; then
        echo "Warning: $legacy_path already exists and was left unchanged." >&2
    else
        ln -s raven "$legacy_path"
        legacy_link_owned=1
        echo "Compatibility link: $legacy_path -> raven"
    fi
}

report_command_status() {
    local binary_path="$1"
    local resolved
    resolved="$(command -v raven || true)"

    echo "RAVEN binary installed: $binary_path"
    if [[ "$resolved" == "$binary_path" ]]; then
        echo "RAVEN is ready. Run it from any directory with: raven"
        return 0
    fi

    echo "Setup is incomplete: the 'raven' command is not available through PATH yet." >&2
    if [[ -n "$resolved" ]]; then
        echo "Your shell currently resolves 'raven' to: $resolved" >&2
    fi
    if [[ "$mode" == "user" ]]; then
        cat >&2 <<'PATH_INSTRUCTIONS'
Add ~/.local/bin to PATH using one of these instructions:

Bash (~/.bashrc):
  echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.bashrc
  source ~/.bashrc

Zsh (~/.zshrc):
  echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
  source ~/.zshrc

Fish:
  fish_add_path ~/.local/bin

RAVEN does not modify shell configuration files automatically. After applying
the appropriate instruction, open a new terminal if necessary and run: raven
PATH_INSTRUCTIONS
    else
        echo "Add /usr/bin to PATH, then run: raven" >&2
    fi
    return 1
}

if [[ "$mode" == "system" ]]; then
    if (( EUID != 0 )); then
        echo "System installation must be run by root. RAVEN itself must never be run with sudo." >&2
        echo "Use '$0 --user' for an unprivileged installation, or package it with the provided PKGBUILD." >&2
        exit 1
    fi
    binary_path="/usr/bin/raven"
    license_path="/usr/share/licenses/raven/LICENSE"
    manifest="/usr/share/raven/installer-manifest"
    raven_prepare_installation "$binary_path" "$license_path" "$manifest"
    begin_installation_transaction "$binary_path" "$license_path" "$manifest" /usr/bin/instl "${manifest}.tmp.$$"
    install -Dm755 "$binary_source" "$binary_path"
    install -Dm644 LICENSE "$license_path"
    create_legacy_link "$binary_path" /usr/bin/instl "$manifest"
    raven_write_manifest "$binary_path" "$license_path" "$manifest" "$legacy_link_owned"
    finish_installation_transaction
    report_command_status "$binary_path"
else
    bin_dir="${HOME}/.local/bin"
    binary_path="${bin_dir}/raven"
    license_path="${HOME}/.local/share/licenses/raven/LICENSE"
    manifest="${HOME}/.local/share/raven/installer-manifest"
    raven_prepare_installation "$binary_path" "$license_path" "$manifest"
    begin_installation_transaction "$binary_path" "$license_path" "$manifest" "${bin_dir}/instl" "${manifest}.tmp.$$"
    install -Dm755 "$binary_source" "$binary_path"
    install -Dm644 LICENSE "$license_path"
    create_legacy_link "$binary_path" "${bin_dir}/instl" "$manifest"
    raven_write_manifest "$binary_path" "$license_path" "$manifest" "$legacy_link_owned"
    finish_installation_transaction
    report_command_status "$binary_path"
fi
