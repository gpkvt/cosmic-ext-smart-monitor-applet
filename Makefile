APP_NAME := cosmic-smartenergy-monitor
APP_ID := com.gpkvt.CosmicSmartEnergyMonitor

PREFIX ?= /usr/local
BINDIR ?= $(PREFIX)/bin
DATADIR ?= $(if $(filter /usr/local,$(PREFIX)),/usr/share,$(PREFIX)/share)
SUDO ?= sudo
DESKTOP_FILE := $(DATADIR)/applications/$(APP_ID).desktop
ICON_FILE := $(DATADIR)/icons/hicolor/scalable/apps/$(APP_ID).svg
HEADLESS_UNIT := $(HOME)/.config/systemd/user/cosmic-smartenergy-monitor-headless.service

UPDATE ?= 1
HEADLESS ?= 0
MKDOCS ?= mkdocs
PYTHON ?= python3

.PHONY: build update install install-current install-files install-headless reload uninstall uninstall-files uninstall-headless docs docs-serve

build:
	cargo build --release --locked

update:
	git pull --ff-only

install:
	clear || true
	@if [ "$(UPDATE)" = "1" ]; then $(MAKE) update; fi
	$(MAKE) install-current

install-current:
	$(MAKE) build
	$(SUDO) $(MAKE) install-files BINDIR="$(BINDIR)" DATADIR="$(DATADIR)"
	$(MAKE) install-headless
	$(MAKE) reload

install-files:
	install -Dm0755 target/release/$(APP_NAME) "$(BINDIR)/$(APP_NAME)"
	install -d "$(DATADIR)/applications"
	sed 's|^Exec=.*|Exec=$(abspath $(BINDIR)/$(APP_NAME))|' data/$(APP_ID).desktop > "$(DESKTOP_FILE).tmp"
	install -D -m0644 "$(DESKTOP_FILE).tmp" "$(DESKTOP_FILE)"
	rm -f "$(DESKTOP_FILE).tmp"
	install -Dm0644 data/$(APP_ID).svg "$(ICON_FILE)"

install-headless:
	@if [ "$$(id -u)" != "0" ] && { [ "$(HEADLESS)" = "1" ] || [ -f "$(HEADLESS_UNIT)" ]; }; then \
		install -d "$(dir $(HEADLESS_UNIT))" && \
		sed 's|^ExecStart=.*|ExecStart=$(abspath $(BINDIR)/$(APP_NAME)) --headless|' packaging/cosmic-smartenergy-monitor-headless.service > "$(HEADLESS_UNIT)"; \
	fi
	@if [ -f "$(HEADLESS_UNIT)" ] && [ "$$(id -u)" != "0" ] && command -v systemctl >/dev/null; then \
		systemctl --user daemon-reload && \
		if systemctl --user is-active --quiet cosmic-smartenergy-monitor-headless.service; then systemctl --user try-restart cosmic-smartenergy-monitor-headless.service; fi; \
	fi

reload:
	@# Match the entire command line, not Linux's truncated process name.
	@# The headless service has an argument and is restarted separately.
	@if pkill -u "$$(id -u)" -f -x "$$(printf '%s\n' "$(abspath $(BINDIR)/$(APP_NAME))" | sed 's/[][\\.^$$*+?(){}|]/\\&/g')"; then \
		echo "Reloading COSMIC SmartEnergy Monitor..."; \
	else \
		status=$$?; \
		if [ "$$status" -ne 1 ]; then exit "$$status"; fi; \
		echo "Applet is not running; it will load when started by COSMIC."; \
	fi

uninstall-headless:
	@if command -v systemctl >/dev/null; then systemctl --user disable --now cosmic-smartenergy-monitor-headless.service >/dev/null 2>&1 || true; fi
	rm -f "$(HEADLESS_UNIT)"
	@if command -v systemctl >/dev/null; then systemctl --user daemon-reload >/dev/null 2>&1 || true; fi

uninstall: uninstall-headless
	$(SUDO) $(MAKE) uninstall-files BINDIR="$(BINDIR)" DATADIR="$(DATADIR)"

uninstall-files:
	rm -f "$(BINDIR)/$(APP_NAME)" "$(DESKTOP_FILE)" "$(ICON_FILE)"

# Optional offline user handbook; independent of the Rust build and install.
docs:
	$(MKDOCS) build --strict

docs-serve: docs
	$(PYTHON) -m http.server --bind 127.0.0.1 --directory site 8000
