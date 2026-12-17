PREFIX ?= /usr
CARGO ?= cargo

build:
	$(CARGO) build --release

install: build
	install -Dm755 target/release/nu-audio-control $(DESTDIR)$(PREFIX)/bin/nu-audio-control
	install -Dm644 nu-audio-control.desktop $(DESTDIR)$(PREFIX)/share/applications/nu-audio-control.desktop
	install -Dm644 nu-audio-control-autostart.desktop $(DESTDIR)/etc/xdg/autostart/nu-audio-control.desktop
	install -Dm644 assets/nu-audio-control-icon.svg $(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/nu-audio-control.svg
	install -Dm644 assets/nu-audio-control-icon.png $(DESTDIR)$(PREFIX)/share/icons/hicolor/512x512/apps/nu-audio-control.png
	install -Dm644 69-evga-nu-audio.rules $(DESTDIR)/etc/udev/rules.d/69-evga-nu-audio.rules
	rm -f $(DESTDIR)/etc/udev/rules.d/99-evga-nu-audio.rules
	rm -f $(DESTDIR)$(PREFIX)/bin/nu-audio-ctl $(DESTDIR)$(PREFIX)/bin/nu-audio-gui $(DESTDIR)$(PREFIX)/share/applications/nu-audio-gui.desktop

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/nu-audio-control \
		$(DESTDIR)$(PREFIX)/share/applications/nu-audio-control.desktop \
		$(DESTDIR)/etc/xdg/autostart/nu-audio-control.desktop \
		$(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/nu-audio-control.svg \
		$(DESTDIR)$(PREFIX)/share/icons/hicolor/512x512/apps/nu-audio-control.png \
		$(DESTDIR)/etc/udev/rules.d/69-evga-nu-audio.rules \
		$(DESTDIR)/etc/udev/rules.d/99-evga-nu-audio.rules

.PHONY: build install uninstall
