# Implementation status

## Current state

RAVEN 0.1.0 is a feature-complete release candidate. Version 1.0 is not declared yet: the project still needs publication metadata and validation on a host with Flatpak installed. Real system-mutating transactions were intentionally not run by the automated test suite.

## Implemented

- Modular Rust application with `instl` executable, monochrome responsive ratatui UI, shared pixel-arcade wordmark with offset shadow, and the user's dagger-and-snake emblem converted to a compact monochrome terminal asset.
- Main menu, keyboard/mouse navigation, global help/log/refresh/exit keys and small-terminal rendering.
- English and Russian TOML localization with matching-key tests.
- Persistent validated TOML configuration, system-locale detection and immediate settings saving.
- Debounced asynchronous live search with stale-response rejection.
- Official repository search/details/install/remove/installed listing and pacman transaction previews.
- AUR search/details/install/remove and full pacman + AUR update discovery/transactions through yay.
- Explicit incomplete-preview warning with real `yay -Si` metadata because yay cannot print a complete AUR build transaction.
- Flatpak search/details/install/remove/installed listing, configured remotes, consented Flatpak installation and Flathub setup.
- Local `.pkg.tar.zst` browser, manual paths, canonical validation, pacman metadata and local installation previews.
- Multi-package selection, cross-source Arch name-conflict prevention and explicit installation/removal/update confirmations.
- Normal and unused-dependency removal modes without forced pacman flags.
- Full system upgrades using one `yay -Syu` command, never separate pacman/yay upgrades and never implicit Flatpak updates.
- Real terminal handoff for sudo/package-manager interaction, immediate output forwarding, in-memory logs and session history.
- Honest operation summary without fabricated percentages; package counts are reported only when reliable.
- Pacman cache-size inspection, configurable warning, ignore/30-minute reminder and confirmed `paccache -r` cleanup.
- Consented yay bootstrap with prerequisite checks, official clone, PKGBUILD inspection, user build and pacman installation.
- English/Russian documentation, MIT license, user/system install scripts and a reproducible PKGBUILD template.

## Automated verification

All completed successfully on Arch Linux with stable Rust 1.100.1:

```text
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test                         # 49 tests passed
cargo build --release
```

Additional checks:

- Read-only parsing/preview behavior checked against the host's real pacman and yay output.
- Startup, menu rendering, F10 exit and terminal restoration checked in a pseudo-terminal.
- Real pacman live search and details/transaction-preview navigation checked in a pseudo-terminal without confirming a transaction.
- Install/uninstall scripts checked with `bash -n`.
- Non-TTY invocation is rejected safely.
- No automated test installs, removes or updates real packages.

## Before publishing 1.0

- Replace the explicit PKGBUILD/Cargo repository placeholders with the real published repository, release source, maintainer and checksums.
- Exercise Flatpak workflows on a host where Flatpak and a test remote are available.
- Perform controlled manual transactions with disposable test packages to validate sudo policies and the target system's yay configuration.
- Add terminal screenshots to the README if desired.
