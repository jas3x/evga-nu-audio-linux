# Maintainer: jas3x <jas3x@https://github.com>
pkgname=nu-audio-ctl-git
pkgver=0.1.0.r3.g68e122c
pkgrel=1
pkgdesc="Linux userspace output relay and Maxim DS1882 headphone amp controller for EVGA NU Audio"
arch=('any')
url="https://github.com/jas3x/evga-nu-audio-linux"
license=('MIT')
depends=('python' 'python-pyusb')
makedepends=('git')
provides=('nu-audio-ctl')
conflicts=('nu-audio-ctl')
source=("git+https://github.com/jas3x/evga-nu-audio-linux.git")
sha256sums=('SKIP')

pkgver() {
    cd "$srcdir/evga-nu-audio-linux"
    printf "0.1.0.r%s.g%s" "$(git rev-list --count HEAD)" "$(git rev-parse --short HEAD)"
}

package() {
    cd "$srcdir/evga-nu-audio-linux"
    install -Dm755 nu-audio-ctl "$pkgdir/usr/bin/nu-audio-ctl"
    install -Dm644 99-evga-nu-audio.rules "$pkgdir/usr/lib/udev/rules.d/99-evga-nu-audio.rules"
    install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
