# Build and install reef with Cargo.
#
#   make                              build the release binary
#   make test                         run the test suite
#   make check                        run fmt, clippy, and the tests
#   make install                      install to $(PREFIX)/bin (default /usr/local)
#   make PREFIX=$$HOME/.local install install for the current user
#   make DESTDIR=/tmp/stage install   staged install, for packaging
#   make install-shell                list the installed binary in /etc/shells
#                                     (needs root; run after install)
#   make uninstall                    remove the installed binary
#   make clean                        remove build output

CARGO ?= cargo
INSTALL ?= install
PREFIX ?= /usr
DESTDIR ?=
BINDIR ?= $(PREFIX)/bin
SHELLS_FILE ?= /etc/shells

BIN := reef
TARGET_BIN := target/release/$(BIN)

.PHONY: all build test fmt clippy check install install-shell uninstall clean

all: build

build:
	$(CARGO) build --release --locked

test:
	$(CARGO) test --locked

fmt:
	$(CARGO) fmt --check

clippy:
	$(CARGO) clippy --locked --all-targets

check: fmt clippy test

# Where packages put system-wide manifests. Reef reads this path as it is,
# so DESTDIR only changes where `make install` puts the folder.
VENDOR_COMPLETIONS_DIR := /usr/share/reef/vendor_completions.d

install: build
	$(INSTALL) -d "$(DESTDIR)$(BINDIR)"
	$(INSTALL) -m 755 $(TARGET_BIN) "$(DESTDIR)$(BINDIR)/$(BIN)"
	$(INSTALL) -d "$(DESTDIR)$(VENDOR_COMPLETIONS_DIR)"

# Lists the installed binary in $(SHELLS_FILE), so `chsh` accepts it as a
# login shell. When BINDIR is /usr/bin, /bin is a symlink to it on merged-usr
# systems, so /bin/reef is listed too. Adds lines only when they are missing,
# and never removes one. Run it as root after `make install`.
SHELL_PATHS := $(BINDIR)/$(BIN) $(if $(filter /usr/bin,$(BINDIR)),/bin/$(BIN))

install-shell:
	@for shell in $(SHELL_PATHS); do \
		if grep -Fxq "$$shell" "$(SHELLS_FILE)" 2>/dev/null; then \
			echo "$$shell is already listed in $(SHELLS_FILE)"; \
		else \
			echo "$$shell" >> "$(SHELLS_FILE)" || exit 1; \
			echo "added $$shell to $(SHELLS_FILE)"; \
		fi; \
	done; \
	echo "to make it your login shell, run: chsh -s $(BINDIR)/$(BIN)"

uninstall:
	rm -f "$(DESTDIR)$(BINDIR)/$(BIN)"

clean:
	$(CARGO) clean
