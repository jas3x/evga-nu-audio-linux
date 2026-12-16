pkgname=nu-audio-ctl-git
pkgver=0.1.0
pkgrel=1
pkgdesc="Linux userspace relay and DS1882 headphone amp controller for EVGA NU Audio"
arch=('any')
url="https://github.com/jas3x/evga-nu-audio-linux"
license=('MIT')
depends=('python' 'python-pyusb')
source=("git+https://github.com/jas3x/evga-nu-audio-linux.git")
sha256sums=('SKIP')
package() {
    cd "$srcdir/evga-nu-audio-linux"
    install -Dm755 nu-audio-ctl "$pkgdir/usr/bin/nu-audio-ctl"
    install -Dm644 99-evga-nu-audio.rules "$pkgdir/usr/lib/udev/rules.d/99-evga-nu-audio.rules"
    install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
