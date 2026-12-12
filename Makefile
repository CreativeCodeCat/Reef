# Build and install reef with Cargo.
#
#   make                              build the release binary
#   make test                         run the test suite
#   make check                        run fmt, clippy, and the tests
#   make install                      install to $(PREFIX)/bin (default /usr/local)
#   make PREFIX=$$HOME/.local install install for the current user
#   make DESTDIR=/tmp/stage install   staged install, for packaging
#   make uninstall                    remove the installed binary
#   make clean                        remove build output

CARGO ?= cargo
INSTALL ?= install
PREFIX ?= /usr/local
DESTDIR ?=
BINDIR ?= $(PREFIX)/bin

BIN := reef
TARGET_BIN := target/release/$(BIN)

.PHONY: all build test fmt clippy check install uninstall clean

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

install: build
	$(INSTALL) -d "$(DESTDIR)$(BINDIR)"
	$(INSTALL) -m 755 $(TARGET_BIN) "$(DESTDIR)$(BINDIR)/$(BIN)"

uninstall:
	rm -f "$(DESTDIR)$(BINDIR)/$(BIN)"

clean:
	$(CARGO) clean
