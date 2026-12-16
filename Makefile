PREFIX ?= /usr
install:
	install -Dm755 nu-audio-ctl $(DESTDIR)$(PREFIX)/bin/nu-audio-ctl
	install -Dm755 nu-audio-gui $(DESTDIR)$(PREFIX)/bin/nu-audio-gui
	install -Dm644 nu-audio-gui.desktop $(DESTDIR)$(PREFIX)/share/applications/nu-audio-gui.desktop
	install -Dm644 69-evga-nu-audio.rules $(DESTDIR)/etc/udev/rules.d/69-evga-nu-audio.rules
	rm -f $(DESTDIR)/etc/udev/rules.d/99-evga-nu-audio.rules
uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/nu-audio-ctl $(DESTDIR)$(PREFIX)/bin/nu-audio-gui $(DESTDIR)$(PREFIX)/share/applications/nu-audio-gui.desktop $(DESTDIR)/etc/udev/rules.d/69-evga-nu-audio.rules $(DESTDIR)/etc/udev/rules.d/99-evga-nu-audio.rules
