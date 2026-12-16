PREFIX ?= /usr
install:
	install -Dm755 nu-audio-ctl $(DESTDIR)$(PREFIX)/bin/nu-audio-ctl
	install -Dm644 99-evga-nu-audio.rules $(DESTDIR)/etc/udev/rules.d/99-evga-nu-audio.rules
uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/nu-audio-ctl $(DESTDIR)/etc/udev/rules.d/99-evga-nu-audio.rules
