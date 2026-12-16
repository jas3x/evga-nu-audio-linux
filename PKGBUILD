# Maintainer: jas3x <jas3x@https://github.com/jas3x/evga-nu-audio-linux>
pkgname=nu-audio-ctl-git
pkgver=0.2.0
pkgrel=1
pkgdesc="Linux userspace driver, CLI, and PyQt6 GUI control panel for EVGA NU Audio"
arch=('any')
url="https://github.com/jas3x/evga-nu-audio-linux"
license=('MIT')
depends=('python' 'python-pyusb')
optdepends=(
    'python-pyqt6: for the graphical control panel (nu-audio-gui)'
    'pipewire: for DSP effects, microphone noise reduction, and sample-rate control'
    'pipewire-pulse: for pactl line-in/default-node control'
    'wireplumber: PipeWire session manager'
    'swh-plugins: LADSPA plugins for the DSP equalizer, compressor, and reverb'
    'polkit: for saving the boot udev rule from the GUI'
)
makedepends=('git')
provides=('nu-audio-ctl')
conflicts=('nu-audio-ctl')
source=("git+https://github.com/jas3x/evga-nu-audio-linux.git")
sha256sums=('SKIP')
pkgver() {
    cd "$srcdir/evga-nu-audio-linux"
    printf "0.2.0.r%s.g%s" "$(git rev-list --count HEAD)" "$(git rev-parse --short HEAD)"
}
package() {
    cd "$srcdir/evga-nu-audio-linux"
    install -Dm755 nu-audio-ctl "$pkgdir/usr/bin/nu-audio-ctl"
    install -Dm755 nu-audio-gui "$pkgdir/usr/bin/nu-audio-gui"
    install -Dm644 nu-audio-gui.desktop "$pkgdir/usr/share/applications/nu-audio-gui.desktop"
    install -Dm644 69-evga-nu-audio.rules "$pkgdir/usr/lib/udev/rules.d/69-evga-nu-audio.rules"
    install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
