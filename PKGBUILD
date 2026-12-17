# Maintainer: jas3x <jas3x@https://github.com/jas3x/nu-audio-control>
pkgname=nu-audio-control-git
pkgver=1.0.0
pkgrel=1
pkgdesc="Rust + Slint control panel and agent service for EVGA NU Audio on Linux"
arch=('x86_64' 'aarch64')
url="https://github.com/jas3x/nu-audio-control"
license=('PolyForm-Noncommercial-1.0.0')
depends=('glibc' 'gcc-libs' 'libusb' 'systemd-libs' 'libxkbcommon' 'wayland' 'libx11' 'fontconfig' 'freetype2' 'libpng' 'bzip2' 'brotli' 'expat' 'zlib')
optdepends=(
    'pipewire: for DSP effects, microphone noise reduction, and sample-rate control'
    'pipewire-pulse: for pactl line-in/default-node control'
    'wireplumber: PipeWire session manager'
    'swh-plugins: LADSPA plugins for the DSP equalizer, compressor, and reverb'
    'polkit: for saving the boot udev rule from the app'
)
makedepends=('git' 'rust')
provides=('nu-audio-control')
conflicts=('nu-audio-control' 'nu-audio-ctl-git')
source=("git+https://github.com/jas3x/nu-audio-control.git")
sha256sums=('SKIP')
pkgver() {
    cd "$srcdir/nu-audio-control"
    printf "1.0.0.r%s.g%s" "$(git rev-list --count HEAD)" "$(git rev-parse --short HEAD)"
}
prepare() {
    cd "$srcdir/nu-audio-control"
    cargo fetch --locked --target "$(rustc -vV | sed -n 's/host: //p')"
}
build() {
    cd "$srcdir/nu-audio-control"
    cargo build --frozen --release
}
package() {
    cd "$srcdir/nu-audio-control"
    install -Dm755 target/release/nu-audio-control "$pkgdir/usr/bin/nu-audio-control"
    install -Dm644 nu-audio-control.desktop "$pkgdir/usr/share/applications/nu-audio-control.desktop"
    install -Dm644 nu-audio-control-autostart.desktop "$pkgdir/etc/xdg/autostart/nu-audio-control.desktop"
    install -Dm644 assets/nu-audio-control-icon.svg "$pkgdir/usr/share/icons/hicolor/scalable/apps/nu-audio-control.svg"
    install -Dm644 assets/nu-audio-control-icon.png "$pkgdir/usr/share/icons/hicolor/512x512/apps/nu-audio-control.png"
    install -Dm644 69-evga-nu-audio.rules "$pkgdir/usr/lib/udev/rules.d/69-evga-nu-audio.rules"
    install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
