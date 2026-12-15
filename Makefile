PREFIX ?= /usr/local
DESTDIR ?=
CARGO ?= cargo

BIN := hyprcustard
# Follows the wallpaper for the Colors page; installed beside the app, which
# looks for it there first.
WATCH := custard-watch
QMLLINT ?= qmllint
QML_FILES := $(shell find crates/custard-gui/qml -name '*.qml')

.PHONY: all build release test check install uninstall clean shots aur-bin icons shaders local-pkg live dots-live \
	upstream-check bump style style-gallery style-test style-spec

all: release

build: style
	$(CARGO) build

release: style
	$(CARGO) build --release

# Custard, the app's Qt 6 style: a style plugin in plain C++ against
# qt6-base alone, built with qt6-base's own moc. Public Qt API only, so a
# qt6-base update does not need it rebuilt. Built under target/ in a
# styles/ folder, so QT_PLUGIN_PATH=$(STYLE_DIR) loads it without installing.
STYLE_DIR := target/qtstyle
STYLE_SO := $(STYLE_DIR)/styles/libcustard-style.so
STYLE_SRC := qtstyle/plugin.cpp qtstyle/style.cpp qtstyle/neu.cpp
STYLE_HDR := qtstyle/style.h qtstyle/neu.h qtstyle/spec.h qtstyle/custard.json
CXX ?= g++
MOC ?= $(shell pkg-config --variable=libexecdir Qt6Core)/moc
QT_WIDGETS_FLAGS = $(shell pkg-config --cflags Qt6Widgets)
QT_WIDGETS_LIBS = $(shell pkg-config --libs Qt6Widgets)
STYLE_CXXFLAGS ?= -O2 -g0
style: $(STYLE_SO)
$(STYLE_SO): $(STYLE_SRC) $(STYLE_HDR)
	@mkdir -p $(STYLE_DIR)/styles
	$(MOC) $(QT_WIDGETS_FLAGS) qtstyle/style.h -o $(STYLE_DIR)/moc_style.cpp
	$(MOC) $(QT_WIDGETS_FLAGS) qtstyle/plugin.cpp -o $(STYLE_DIR)/plugin.moc
	$(CXX) $(CPPFLAGS) $(STYLE_CXXFLAGS) $(CXXFLAGS) -std=c++17 -fPIC -shared -fvisibility=hidden \
		-Wall -Wextra -DQT_NO_DEBUG -I$(STYLE_DIR) -Iqtstyle $(QT_WIDGETS_FLAGS) \
		$(STYLE_SRC) $(STYLE_DIR)/moc_style.cpp $(LDFLAGS) $(QT_WIDGETS_LIBS) -o $@

# A sheet of every widget the style draws, in every state, as a PNG:
# target/qtstyle/gallery.png (and gallery-light.png, on a light palette),
# the same two in Frosted acrylic (gallery-acrylic*.png), whose clear
# parts are left clear: lay them over a picture to judge them, and two in
# neubrutalism (gallery-brutal*.png). Offscreen;
# nothing is put on screen. GALLERY_PALETTE picks the palette file for the
# dark ones, which is otherwise yours from qt6ct. Your custard.conf is not
# read: each sheet names its own.
GALLERY_PALETTE ?=
GALLERY_ENV = env -u QT_QPA_PLATFORMTHEME -u QT_STYLE_OVERRIDE QT_QPA_PLATFORM=offscreen \
	QT_PLUGIN_PATH=$(CURDIR)/$(STYLE_DIR)
GALLERY_DARK = $(if $(GALLERY_PALETTE),CUSTARD_QT_PALETTE=$(GALLERY_PALETTE))
GALLERY_LIGHT = CUSTARD_QT_PALETTE=$(CURDIR)/qtstyle/gallery-light.conf
GALLERY_SOLID = CUSTARD_STYLE_CONF=$(CURDIR)/$(STYLE_DIR)/no-such.conf
GALLERY_ACRYLIC = CUSTARD_STYLE_CONF=$(CURDIR)/qtstyle/gallery-acrylic.conf
GALLERY_BRUTAL = CUSTARD_STYLE_CONF=$(CURDIR)/qtstyle/gallery-brutal.conf
style-gallery: $(STYLE_SO) qtstyle/gallery.cpp qtstyle/gallery-light.conf qtstyle/gallery-acrylic.conf \
		qtstyle/gallery-brutal.conf
	$(CXX) $(STYLE_CXXFLAGS) -std=c++17 -fPIC $(QT_WIDGETS_FLAGS) qtstyle/gallery.cpp \
		$(QT_WIDGETS_LIBS) -o $(STYLE_DIR)/gallery
	$(GALLERY_ENV) $(GALLERY_SOLID) $(GALLERY_DARK) $(STYLE_DIR)/gallery $(STYLE_DIR)/gallery.png
	$(GALLERY_ENV) $(GALLERY_SOLID) $(GALLERY_LIGHT) $(STYLE_DIR)/gallery $(STYLE_DIR)/gallery-light.png
	$(GALLERY_ENV) $(GALLERY_ACRYLIC) $(GALLERY_DARK) $(STYLE_DIR)/gallery $(STYLE_DIR)/gallery-acrylic.png
	$(GALLERY_ENV) $(GALLERY_ACRYLIC) $(GALLERY_LIGHT) $(STYLE_DIR)/gallery $(STYLE_DIR)/gallery-acrylic-light.png
	$(GALLERY_ENV) $(GALLERY_BRUTAL) $(GALLERY_DARK) $(STYLE_DIR)/gallery $(STYLE_DIR)/gallery-brutal.png
	$(GALLERY_ENV) $(GALLERY_BRUTAL) $(GALLERY_LIGHT) $(STYLE_DIR)/gallery $(STYLE_DIR)/gallery-brutal-light.png

# Checks the style against the no-motion rule: a pointer passing over an
# open list or menu never scrolls it. Offscreen.
style-test: $(STYLE_SO) qtstyle/motion.cpp
	$(CXX) $(STYLE_CXXFLAGS) -std=c++17 -fPIC $(shell pkg-config --cflags Qt6Widgets Qt6Test) \
		qtstyle/motion.cpp $(shell pkg-config --libs Qt6Widgets Qt6Test) -o $(STYLE_DIR)/motion
	env -u QT_QPA_PLATFORMTHEME -u QT_STYLE_OVERRIDE QT_QPA_PLATFORM=offscreen \
		QT_PLUGIN_PATH=$(CURDIR)/$(STYLE_DIR) $(STYLE_DIR)/motion

# The engine is where the decisions live, and it needs no display to test.
test:
	$(CARGO) test -p custard-core

# clippy builds the crate, and that build is what writes the QML module the
# linter needs to resolve `import dev.hyprcustard.gui` — so it has to come
# first. qmllint reads what the running engine tolerates but no static tool
# should have to: reserved words, shadowed properties, bindings to nothing.
check:
	$(CARGO) fmt --check
	$(CARGO) clippy --all-targets -- -D warnings -A clippy::field_reassign_with_default
	$(QMLLINT) -I target/cxxqt/qml_modules $(QML_FILES)

# No `release` prerequisite on purpose: this target is run under sudo, and a
# build as root leaves root-owned artifacts in target/ that the next ordinary
# `cargo build` cannot clean. Build first, as yourself, then install.
install:
	@for b in target/release/$(BIN) target/release/$(WATCH) $(STYLE_SO); do test -f $$b || { \
		echo "$$b is missing - run \`make release\` first"; \
		exit 1; }; done
	install -Dm755 target/release/$(BIN) $(DESTDIR)$(PREFIX)/bin/$(BIN)
	install -Dm755 target/release/$(WATCH) $(DESTDIR)$(PREFIX)/bin/$(WATCH)
	install -Dm755 $(STYLE_SO) $(DESTDIR)$(PREFIX)/lib/qt6/plugins/styles/libcustard-style.so
	install -Dm644 packaging/$(BIN).desktop \
		$(DESTDIR)$(PREFIX)/share/applications/$(BIN).desktop
	install -Dm644 crates/custard-gui/icons/$(BIN).svg \
		$(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/$(BIN).svg
	install -Dm644 LICENSE $(DESTDIR)$(PREFIX)/share/licenses/$(BIN)/LICENSE
	install -Dm644 README.md $(DESTDIR)$(PREFIX)/share/doc/$(BIN)/README.md

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/$(BIN)
	rm -f $(DESTDIR)$(PREFIX)/bin/$(WATCH)
	rm -f $(DESTDIR)$(PREFIX)/lib/qt6/plugins/styles/libcustard-style.so
	rm -f $(DESTDIR)$(PREFIX)/share/applications/$(BIN).desktop
	rm -f $(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/$(BIN).svg
	rm -rf $(DESTDIR)$(PREFIX)/share/licenses/$(BIN)
	rm -rf $(DESTDIR)$(PREFIX)/share/doc/$(BIN)

# The PNGs the app shows its icon with, rendered from the SVGs. Qt reads a
# PNG without the qt6-svg package, which the app does not otherwise need.
# Committed, so building does not need rsvg-convert; run this after
# changing an SVG.
ICONS := crates/custard-gui/icons
icons:
	rsvg-convert -w 64 -h 64 $(ICONS)/hyprcustard-tray.svg -o $(ICONS)/hyprcustard-tray.png
	rsvg-convert -w 128 -h 128 $(ICONS)/hyprcustard.svg -o $(ICONS)/hyprcustard.png

# After each Hyprland update: the tests that start a nested, headless
# Hyprland of their own and check what the app writes loads in it. When they
# pass on a newer Hyprland, raise TESTED in crates/custard-core/src/notices.rs,
# which is what the app tells users it was tested with.
live:
	$(CARGO) test -p custard-core --test first_run_nested --test rules_nested \
	  --test themes_nested --test colors_nested --test bar_nested \
	  -- --ignored --test-threads=1

# Real people's configs, each run in a nested Hyprland inside a sandbox
# (scripts/sandbox: no network, no real home), checked as they are, after a
# save and after taking the app out. DOTS is a folder of cloned dotfiles.
dots-live:
	scripts/dots-live $(DOTS)

# Before every release: the HyprWindowShade and Fishsticks & Custard people
# actually get, against what hyprcustard writes for them and mirrors of them.
# Lists what is gone, changed or new, and fails until each is adjusted or
# acknowledged. See scripts/upstream-check and crates/custard-core/src/upstream.rs.
upstream-check:
	scripts/upstream-check

# A release's version bump, once the upstream check passes:
# `make bump VERSION=0.9.2`, then commit (with packaging/upstream.toml), push
# and tag.
bump: upstream-check
	@test -n "$(VERSION)" || { echo "usage: make bump VERSION=x.y.z"; exit 1; }
	sed -i 's/^version = ".*"$$/version = "$(VERSION)"/' Cargo.toml
	sed -i 's/^pkgver=.*/pkgver=$(VERSION)/' packaging/PKGBUILD
	$(CARGO) update -w -q

# The app's shape shader and the bar's copy, compiled for every graphics API Qt can use.
# Committed, so building does not need qsb (qt6-shadertools); run this after
# changing the .frag.
SHADERS := crates/custard-gui/shaders
QSB ?= /usr/lib/qt6/bin/qsb
# One shape shader: the window's, which the bar ships too (a test holds the
# two .qsb files the same).
shaders:
	$(QSB) --glsl "100 es,120,150" --hlsl 50 --msl 12 -o $(SHADERS)/neu.frag.qsb $(SHADERS)/neu.frag
	cp $(SHADERS)/neu.frag.qsb crates/custard-core/bar/neu.frag.qsb

# Write style/spec.toml's numbers into the window's and the bar's Theme.qml
# and qtstyle/spec.h. A test fails while they differ from the spec.
# Fishsticks & Custard draws its popup in the same styles from a copy of its
# own: FSC=<its checkout> writes that too, with the shader. Until it has been
# done and released, `make upstream-check` says so.
style-spec:
	CUSTARD_SPEC_WRITE=1 CUSTARD_SPEC_FSC="$(abspath $(FSC))" $(CARGO) test -q -p custard-core --lib style_spec
	@if [ -n "$(FSC)" ]; then \
		git -C "$(FSC)" diff --quiet -- crates/fsc-app/shaders/neu.frag || "$(FSC)/packaging/release/shaders.sh"; \
		echo "FSC's copy is written: commit it there."; \
	else \
		echo "FSC has a copy of its own: make style-spec FSC=<its checkout> writes it."; \
	fi

# A pacman package of what is committed here, for using hyprcustard as a
# user would between releases: see packaging/local/PKGBUILD. Built from a
# copy under target/, since makepkg writes the version into the PKGBUILD it
# runs. The build folder is kept, so the next build only compiles what
# changed. Install the package with the `sudo pacman -U` line this prints.
LOCAL_PKG := target/local-pkg
local-pkg:
	@git diff --quiet HEAD || echo "note: uncommitted changes are not in the package"
	@mkdir -p $(LOCAL_PKG)
	cp packaging/local/PKGBUILD $(LOCAL_PKG)/PKGBUILD
	cd $(LOCAL_PKG) && CUSTARD_REPO=$(CURDIR) makepkg -f
	@echo
	@echo "Install it with:"
	@cd $(LOCAL_PKG) && for p in $$(CUSTARD_REPO=$(CURDIR) makepkg --packagelist); do \
		echo "  sudo pacman -U $$p"; done

# Render every page to a PNG without a compositor. On OpenGL rather than the
# software renderer, which cannot run the shape shader and would show every
# card flat.
shots: build
	@mkdir -p shots
	CUSTARD_SHOT_DIR=$(PWD)/shots QT_QPA_PLATFORM=offscreen \
		QT_QUICK_BACKEND=rhi QSG_RHI_BACKEND=opengl \
		./target/debug/$(BIN) || true

# Make the AUR package ready to push: PKGBUILD and .SRCINFO, written back
# into packaging/aur-bin so the repository holds what the AUR gets.
#
# The checksum can only be filled in once the release it names exists, so
# this downloads the published artifact and hashes it rather than trusting
# anything local. `make aur-bin VERSION=0.2.0` packages that release; with no
# VERSION it packages whatever the PKGBUILD already says.
aur-bin:
	@command -v updpkgsums >/dev/null 2>&1 || { \
		echo 'updpkgsums is missing - install pacman-contrib'; exit 1; }
	rm -rf target/aur-bin
	mkdir -p target/aur-bin
	cp packaging/aur-bin/PKGBUILD target/aur-bin/PKGBUILD
	@test -z "$(VERSION)" || sed -i 's/^pkgver=.*/pkgver=$(VERSION)/' target/aur-bin/PKGBUILD
	cd target/aur-bin && updpkgsums && makepkg --printsrcinfo > .SRCINFO
	@! command -v namcap >/dev/null 2>&1 || namcap target/aur-bin/PKGBUILD
	cp target/aur-bin/PKGBUILD target/aur-bin/.SRCINFO packaging/aur-bin/
	@echo
	@echo 'packaging/aur-bin holds the PKGBUILD and .SRCINFO, checksummed against'
	@echo 'the release. Commit them, then to publish:'
	@echo '  git clone ssh://aur@aur.archlinux.org/hyprcustard-bin.git'
	@echo '  cp packaging/aur-bin/PKGBUILD packaging/aur-bin/.SRCINFO hyprcustard-bin/'
	@echo '  cd hyprcustard-bin && git add PKGBUILD .SRCINFO && git commit -m "..." && git push'

clean:
	$(CARGO) clean
