# RAVEN

[English](README.md) · [Русский](README_RU.md)

**RAVEN — A Package Manager for Arch Linux.** The executable is named `raven`.

RAVEN is a keyboard- and mouse-driven terminal UI with a custom monochrome ASCII identity. It uses Arch Linux's real package-management tools instead of reimplementing dependency resolution.

> Development status is tracked in [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md). Version 1.0 is not declared complete until all checks and required workflows listed there are verified.

## Features

- Official repository search, details, installation, removal, installed-package listing and transaction previews through `pacman`.
- AUR search, details, installation, removal and combined pacman + AUR upgrades through `yay`.
- Flatpak search, details, installation, removal and configured-remote support.
- Local `.pkg.tar.zst` browser, metadata inspection and installation through `pacman -U`.
- Debounced live search, package details, multi-package selection and explicit confirmation screens.
- Full system upgrades with one `yay -Syu` transaction; Flatpak is deliberately not included in that workflow.
- Real terminal handoff for sudo passwords and package-manager prompts. Passwords are never read or stored by RAVEN.
- Original operation output retained in memory, with an in-memory session history.
- English and Russian localization, persistent TOML settings, mouse support and responsive layouts.
- Optional pacman cache-size warning and confirmed cleanup through `paccache -r`.

## Requirements

- Arch Linux or a compatible Arch-based system.
- A modern UTF-8 terminal (Kitty, Alacritty, Foot, GNOME Terminal, Konsole and similar).
- Rust stable and Cargo to build from source.
- `pacman` (required), `yay` (AUR and full upgrades), and optionally `flatpak`.
- `pacman-contrib` for cache cleanup.
- `git`, `base-devel`, `makepkg` and `less` if using the guided yay bootstrap.

RAVEN offers to install missing yay or Flatpak support only after consent. The yay procedure clones `https://github.com/Jguer/yay.git`, opens its PKGBUILD for inspection, builds as the normal user and installs the resulting package with pacman. No AUR build is performed as root.

AUR packages are community-maintained and are not officially supported by Arch Linux. Always inspect PKGBUILDs and build files.

## Build and install

```sh
git clone https://github.com/Unc00lkid/RAVEN.git
cd RAVEN
bash scripts/install.sh --user
```

The installer builds the release binary and places it at `~/.local/bin/raven`. It does not modify shell startup files. If `~/.local/bin` is not already in your `PATH`, add it once:

**Bash** (`~/.bashrc`):

```sh
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.bashrc
source ~/.bashrc
```

**Zsh** (`~/.zshrc`):

```sh
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
source ~/.zshrc
```

**Fish**:

```fish
fish_add_path ~/.local/bin
```

The installer prints these instructions automatically and exits with a warning status if `raven` cannot yet be found through `PATH`. It never changes shell configuration files itself and reports **RAVEN is ready** only when the new command actually resolves to the installed binary. Open a new terminal if necessary, then start RAVEN with `raven`.

For a root-run system installation (do **not** run RAVEN itself as root):

```sh
sudo ./scripts/install.sh --system
```

This installs `/usr/bin/raven` and never touches `/usr/bin/install`. For compatibility, the installers also create an `instl -> raven` symbolic link when that legacy path is free or already belongs to RAVEN. Existing unrelated files and links are left unchanged.

### Arch package

The supplied `PKGBUILD` is a template and is not yet a ready-to-publish package recipe: its source archive, checksum and maintainer field still need to be prepared for a tagged release. Until then, use the source installation instructions above.

## Run

```sh
raven
```

Start RAVEN as a normal user. A short monochrome `THE JASON` ASCII animation plays on ordinary interactive startup. It is skipped for arguments, non-interactive invocation, and when `RAVEN_INTERNAL` or `RAVEN_SKIP_ANIMATION` is set. The TUI temporarily leaves the alternate screen during transactions so sudo, pacman, yay and Flatpak can use the actual terminal. Answer their prompts directly. After reviewing the output, press Enter to return to RAVEN.

## Keys

| Key | Action |
| --- | --- |
| Up / Down, mouse wheel | Navigate |
| Enter | Open or select |
| Esc | Back / close dialog |
| Tab | Toggle package selection; remove an item on confirmation |
| Shift+Tab | Remove from the selection panel |
| F1 | Help |
| F2 | Current operation log |
| F5 | Refresh search, installed list or updates |
| F6 | Continue to confirmation |
| Y | Confirm the pending operation |
| N / Enter on `[y/N]` | Cancel the pending operation |
| F10 | Exit |
| S | Cycle sorting in Installed packages |
| D | Toggle normal / unused-dependency removal mode |
| P | Enter a local package path manually |

Mouse clicks select menu entries, packages, settings and confirmation buttons. On confirmation, clicking a selected package removes it from the pending selection.

## Settings and language

Settings are created on first launch at `~/.config/raven/config.toml` (respecting `XDG_CONFIG_HOME`). The default language follows the system locale, with English fallback. Choose **Settings → Language** to switch between English and Русский.

Other settings include search debounce delay, results per page, mouse support, cache warning threshold and yay path. Changes are saved immediately; existing configuration is loaded rather than overwritten on launch.

The theme setting provides **Monochrome** (the default signature palette), **Light**, and **Adaptive**. Adaptive reads the freedesktop color-scheme through XDG Desktop Portal, with desktop-setting fallbacks and Monochrome when no preference is available. It checks for system changes every five seconds and is saved as `adaptive`, not as a resolved palette. `RAVEN_SYSTEM_THEME=dark|light` can be used to override detection for testing.

Operation logs and history exist only for the current process and disappear when RAVEN exits.

## Safety

- No automatic installation, removal, update or cache cleanup.
- The install scripts keep a SHA-256 ownership manifest. Existing binaries and license files are replaced or removed only when they match the previous RAVEN installation; unconfirmed files abort the operation unchanged. Installer transactions restore all touched files and the previous manifest if any step fails.
- No `sh -c` construction from package names or paths.
- No homemade sudo password field and no password storage.
- No `pacman -Rdd` or forced removal of protected components.
- No partial-upgrade workflow; updates use `yay -Syu` as one transaction.
- No Flathub remote is added without consent.
- Preview output comes from the package manager. If a backend cannot provide a reliable preview, RAVEN labels it unavailable rather than inventing dependency or size information. In particular, yay delegates `--print` to pacman and cannot print a complete AUR build transaction, so RAVEN shows real `yay -Si` metadata with an incomplete-preview warning; yay's actual dependency/build plan remains interactive before installation.
- Progress is not represented by fabricated percentages. Completed package counts are shown only when the entire requested operation succeeds.

## Uninstall

```sh
./scripts/uninstall.sh --user
# or, for a system installation:
sudo ./scripts/uninstall.sh --system
```

This removes the `raven` executable, its installed license and only the legacy `instl` link if it points to RAVEN. It does not delete `~/.config/raven/config.toml`; remove that file manually if desired.

## Development checks

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
cargo build --release
bash tests/install_scripts_test.sh
```

Tests use parser fixtures, mock command construction and temporary files. They never install or remove real packages.

## License

MIT — see [LICENSE](LICENSE).

Русская документация: [README_RU.md](README_RU.md).

## Author

made by Unc00lkid -- @meitler
