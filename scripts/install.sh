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

project_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_dir"
cargo build --release --locked

if [[ "$mode" == "system" ]]; then
    if (( EUID != 0 )); then
        echo "System installation must be run by root. RAVEN itself must never be run with sudo." >&2
        echo "Use '$0 --user' for an unprivileged installation, or package it with the provided PKGBUILD." >&2
        exit 1
    fi
    install -Dm755 target/release/instl /usr/bin/instl
    install -Dm644 LICENSE /usr/share/licenses/raven/LICENSE
    echo "Installed /usr/bin/instl"
else
    bin_dir="${HOME}/.local/bin"
    install -Dm755 target/release/instl "${bin_dir}/instl"
    install -Dm644 LICENSE "${HOME}/.local/share/licenses/raven/LICENSE"
    echo "Installed ${bin_dir}/instl"
    case ":${PATH}:" in
        *":${bin_dir}:"*) ;;
        *) echo "Warning: ${bin_dir} is not in PATH. Add it to your shell configuration before running 'instl'." >&2 ;;
    esac
fi
