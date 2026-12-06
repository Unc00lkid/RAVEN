# Maintainer: CONFIGURE BEFORE PUBLISHING
# Set source to the published release archive or a tagged git source. No
# fictional repository URL is provided while the project is unpublished.
pkgname=raven
pkgver=0.1.0
pkgrel=1
pkgdesc='Monochrome terminal package manager for Arch Linux'
arch=('x86_64' 'aarch64')
url='https://github.com/Unc00lkid/RAVEN'
license=('MIT')
install=raven.install
depends=('pacman')
makedepends=('cargo' 'rust')
optdepends=('yay: AUR search, installation and full system updates'
            'flatpak: Flatpak application support'
            'pacman-contrib: package cache cleanup with paccache')
# Replace this local source with a verified published source and checksums.
source=("raven-${pkgver}.tar.gz")
sha256sums=('SKIP')

build() {
  cd "RAVEN-${pkgver}"
  export RUSTUP_TOOLCHAIN=stable
  export CARGO_TARGET_DIR=target
  cargo fetch --locked
  cargo build --release --frozen
}

check() {
  cd "RAVEN-${pkgver}"
  cargo test --frozen
}

package() {
  cd "RAVEN-${pkgver}"
  install -Dm755 "target/release/raven" "${pkgdir}/usr/bin/raven"
  install -Dm644 LICENSE "${pkgdir}/usr/share/licenses/${pkgname}/LICENSE"
  install -Dm644 README.md "${pkgdir}/usr/share/doc/${pkgname}/README.md"
  install -Dm644 README_RU.md "${pkgdir}/usr/share/doc/${pkgname}/README_RU.md"
}
