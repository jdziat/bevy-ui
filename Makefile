# Build and review the example apps.
#
#   make            build every example (debug, fast to compile)
#   make run        run the notes app (a small complete app)
#   make gallery    run the gallery (every widget + state board, with a live Appearance sheet)
#   make shell      run the Prowl-style workspace shell
#   make dataview   run the flagship UiDataView showcase
#   make settings   run the desktop Preferences window
#   make changes    run the code review / diff workbench
#   make hello      run the smallest app
#   make release    optimised build of the examples, copied to ./dist
#   make test       unit and integration tests
#   make e2e        end to end checks in a virtual display (Linux; needs xvfb, imagemagick, python3-xlib)
#   make check      fmt, clippy and tests
#
# Force another OS's look to review it from this machine:  make run SKIN=windows   (gnome, kde, windows, macos)

CARGO ?= cargo
EXAMPLES := hello gallery notes shell dataview settings changes theme
SKIN ?=

ifneq ($(SKIN),)
export BEVY_UI_DESKTOP := $(SKIN)
endif

.PHONY: all examples run notes gallery shell dataview settings changes hello release test e2e check fmt clean help

all: examples

help:
	@sed -n '2,13p' Makefile | sed 's/^# \{0,1\}//'

examples:
	$(CARGO) build -p bevy-ui-app --examples
	@echo
	@echo "Built: $(EXAMPLES). Run one with:  make run | make gallery | make hello"

run notes: examples
	$(CARGO) run -p bevy-ui-app --example notes

gallery: examples
	$(CARGO) run -p bevy-ui-app --example gallery

shell: examples
	$(CARGO) run -p bevy-ui-app --example shell

dataview: examples
	$(CARGO) run -p bevy-ui-app --example dataview

settings: examples
	$(CARGO) run -p bevy-ui-app --example settings

changes: examples
	$(CARGO) run -p bevy-ui-app --example changes

hello: examples
	$(CARGO) run -p bevy-ui-app --example hello

release:
	$(CARGO) build --release -p bevy-ui-app --examples
	mkdir -p dist
	@for e in $(EXAMPLES); do \
	  for f in target/release/examples/$$e target/release/examples/$$e.exe; do \
	    if [ -f $$f ]; then cp $$f dist/; echo "dist/$$(basename $$f)"; fi; \
	  done; \
	done

test:
	$(CARGO) test --workspace

e2e:
	scripts/e2e.sh

fmt:
	$(CARGO) fmt --all

check:
	$(CARGO) fmt --all --check
	$(CARGO) clippy --workspace --all-targets
	$(CARGO) test --workspace

clean:
	$(CARGO) clean
	rm -rf dist
