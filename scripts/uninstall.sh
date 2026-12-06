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

if [[ "$mode" == "system" ]]; then
    if (( EUID != 0 )); then
        echo "System uninstallation must be run by root." >&2
        exit 1
    fi
    rm -f -- /usr/bin/instl /usr/share/licenses/raven/LICENSE
    echo "Removed /usr/bin/instl"
else
    rm -f -- "${HOME}/.local/bin/instl" "${HOME}/.local/share/licenses/raven/LICENSE"
    echo "Removed ${HOME}/.local/bin/instl"
fi
