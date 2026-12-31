# `just jobs=N <recipe>` caps build and test parallelism for that run (test, test-all, lint and anything they call);
# unset (the default) leaves CARGO_BUILD_JOBS / NEXTEST_TEST_THREADS as inherited, or as cargo's own default.
jobs := ""
export CARGO_BUILD_JOBS := if jobs != "" { jobs } else { env_var_or_default('CARGO_BUILD_JOBS', num_cpus()) }
export NEXTEST_TEST_THREADS := if jobs != "" { jobs } else { env_var_or_default('NEXTEST_TEST_THREADS', 'num-cpus') }

# Library crates (apps depend on them from git) plus the app template command ve_template.

# Bare `just` only lists the recipes
default:
    @just --list

# The tests. `just test`: all of them (test-all), the gate run before merging. `just test --changed`: only the
# workspace crates changed against main and the crates that depend on them, what to run before opening a PR
# (uses our internal tooling when available, otherwise falls back to the full suite).
test *flags:
    {{ if flags == "--changed" { "changedtests run" } else { just_executable() + " test-all " + flags } }}

# nextest runs each test in a process of its own: harnesses on parallel threads crash the Vulkan loader (PLT-13).
# It runs no doctests, so cargo test does
test-all:
    cargo nextest run --workspace --no-fail-fast
    cargo test --workspace --doc
    just fuzz-smoke

# The pinned nightly of the fuzz recipes
nightly := "nightly-2026-11-19"
# cargo-fuzz builds for the host's own triple, not the one its binary was built for
fuzz_host_triple := `rustc -vV | sed -n 's/^host: //p'`
# libFuzzer's limits: 1 GiB of memory, no allocation over 128 MiB, 10 s an input; past one is a crash
fuzz_limits := "-rss_limit_mb=1024 -malloc_limit_mb=128 -timeout=10"

# The tests of ve_release, ve_chart_kinds and ve_chart_doc replay every seed; this runs each target past them, new inputs
# in fuzz/smoke.
# Every fuzz target for 300 runs from its seeds: part of `just test`
fuzz-smoke:
    rm -rf fuzz/smoke
    just fuzz manifest smoke -runs=300
    just fuzz unpack smoke -runs=300
    just fuzz touchstone smoke -runs=300
    just fuzz chart_doc smoke -runs=300

# New inputs grow in fuzz/DIR/TARGET (corpus by default), a crash lands in fuzz/artifacts, both out of git; a finding
# goes to the seeds once fixed.
# Fuzz one target of fuzz/ from fuzz/seeds/TARGET: `just fuzz manifest`
[working-directory('fuzz')]
fuzz TARGET DIR="corpus" *args:
    mkdir -p {{ DIR }}/{{ TARGET }}
    cargo +{{ nightly }} fuzz run -O --target {{ fuzz_host_triple }} {{ TARGET }} {{ DIR }}/{{ TARGET }} seeds/{{ TARGET }} -- -max_len=262144 {{ fuzz_limits }} {{ args }}

# First step: the workspace resolves with its lock. A path dependency whose `version` the member's own version does not
# meet (a release that left `ve_basics = { path = "../ve_basics", version = "0.37" }` at 0.38.0) fails here, named by
# cargo; apps taking these crates from git fail on the same requirement (PLT-12).
lint:
    cargo metadata --format-version 1 --locked > /dev/null
    cargo clippy --workspace --all-targets -- -D warnings
    cargo fmt --all --check
    just check-wasm
    just check-features
    just check-shell-deps
    just check-launch-deps

# ve_launch stays std only (CHR-50): the launcher starts on every app start and ve_release builds on it
check-launch-deps:
    ! cargo tree -p ve_launch -e normal --prefix none | rg -v '^ve_launch '

# ve_shell stays eframe-free (CHR-14): apps that keep their shell in a crate without eframe or winit depend on it
check-shell-deps:
    ! cargo tree -p ve_shell -e normal --prefix none | rg '^(eframe|winit|egui_tiles|ve_widget) '

# ve_theme builds with every feature set it declares (fonts, phosphor, icons each need the one before; serde apart)
check-features:
    cargo check -p ve_theme --no-default-features --all-targets
    cargo check -p ve_theme --no-default-features --features fonts --all-targets
    cargo check -p ve_theme --no-default-features --features phosphor,serde --all-targets
    cargo check -p ve_spacemouse --no-default-features --all-targets
    cargo check -p ve_terminal --no-default-features --all-targets

# The crates a wasm32 dashboard build pulls in (PLT-7, PLT-9, BACK-3, BITS, GRAPH, CHART, DIAG, TERM): no std::time/fs/thread/process that
# panics on the web; each crate's clippy.toml backs this with a disallowed-methods list. ve_backdrop twice:
# the CPU painter alone (glow) and with the shader (WebGPU bundle). ve_gpu with WebGPU alone and with WebGL2 beside it,
# as one bundle for every page has it (GPU-9), ve_backdrop's shader in that one. ve_shell and ve_app for a web app on the
# shell (PLT-23), with eframe's wgpu renderer, which the app picks.
check-wasm:
    cargo clippy --target wasm32-unknown-unknown -p ve_dash -p ve_theme -p ve_basics -p ve_frame -p ve_settle -p ve_bits -p ve_device -p ve_graph -p ve_ruler -p ve_ruler_ui -p ve_chart -p ve_chart_kinds -p ve_chart_doc -p ve_chart_typst -p ve_chart_ui -p ve_diagram -p ve_board -p ve_board_ui -p ve_terminal -p ve_settings -p ve_i18n -p ve_picture -p ve_report_ui --features ve_picture/png,ve_settle/frame,ve_settle/serde -- -D warnings
    cargo clippy --target wasm32-unknown-unknown -p ve_view3d -p ve_view3d_web -- -D warnings
    cargo clippy --target wasm32-unknown-unknown -p ve_view3d_web --no-default-features -- -D warnings
    cargo clippy --target wasm32-unknown-unknown -p ve_shell -p ve_app --features eframe/wgpu -- -D warnings
    cargo clippy --target wasm32-unknown-unknown -p ve_backdrop --no-default-features -- -D warnings
    cargo clippy --target wasm32-unknown-unknown -p ve_backdrop --features wgpu -- -D warnings
    cargo clippy --target wasm32-unknown-unknown -p ve_gpu -- -D warnings
    cargo clippy --target wasm32-unknown-unknown -p ve_gpu -p ve_backdrop --features ve_gpu/webgl,ve_backdrop/webgl -- -D warnings

# The page ve_view3d is checked by on WebGL2, built into target/view3d-web with and without the view, and what the view
# adds to a bundle (V3D-9). Needs wasm-bindgen of the locked version, wasm-opt and brotli.
[private]
view3d-page NAME *features:
    cargo build --locked -p ve_view3d_web --target wasm32-unknown-unknown --profile plugin {{ features }}
    mkdir -p target/{{ NAME }}
    wasm-bindgen --target web --no-typescript --out-dir target/{{ NAME }} "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/plugin/ve_view3d_web.wasm"
    wasm-opt -Oz --enable-bulk-memory --enable-multivalue --enable-mutable-globals --enable-nontrapping-float-to-int --enable-reference-types --enable-sign-ext -o target/{{ NAME }}/ve_view3d_web_bg.wasm target/{{ NAME }}/ve_view3d_web_bg.wasm
    cp ve_view3d_web/page/index.html target/{{ NAME }}/
    brotli --force --quality=11 --stdout target/{{ NAME }}/ve_view3d_web_bg.wasm | wc -c

# Check ve_view3d in a headless Chromium and Firefox on WebGL2 against its native pictures: just view3d-web [--serve]
view3d-web *args: (view3d-page "view3d-web")
    cargo run -p ve_view3d_web -- target/view3d-web {{ args }}

# Bytes of a web build, brotli: an egui page alone, then the same page with ve_view3d
view3d-web-size: (view3d-page "view3d-web-bare" "--no-default-features") (view3d-page "view3d-web")

# Build the plugin of the Typst package into it: ve_chart_typst/package/charts.wasm (CHART-11)
typst-plugin:
    cargo build --locked --lib -p ve_chart_typst --target wasm32-unknown-unknown --profile plugin
    cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/plugin/ve_chart_typst.wasm" ve_chart_typst/package/charts.wasm

# Put the Typst package among the local ones of this PC: `#import "@local/scopewright-charts:0.1.0" as charts`
typst-install: typst-plugin
    mkdir -p "${XDG_DATA_HOME:-$HOME/.local/share}/typst/packages/local/scopewright-charts/0.1.0"
    cp ve_chart_typst/package/* "${XDG_DATA_HOME:-$HOME/.local/share}/typst/packages/local/scopewright-charts/0.1.0/"

# Refresh ve_theme's copy of the vhrd_brand palette export (sibling checkout); build.rs makes the constants
brand:
    cp ../vhrd_brand/web/palette.json ve_theme/brand/palette.json

# Check ve_theme's copy of the palette against the sibling vhrd_brand checkout's export
brand-check:
    VHRD_BRAND_EXPORT="$(realpath ../vhrd_brand/web/palette.json)" cargo test -p ve_theme --lib palette_copy_matches_the_brand_export -- --nocapture

# Local install: the app template command (the crates themselves are depended on, not installed)
install:
    cargo build --profile deploy --locked -p ve_template
    cargo install --locked --path ve_template

# Frame rates and memory of windows, hidden, slow and many, on each event loop (PLT-24, PLT-25): needs sway and a GPU
hidden-windows:
    cargo test -p ve_native_fixture --test it -- --include-ignored --nocapture --test-threads 1

# Open the demo of every crate: just demo [--page NAME] [--socket PATH] (`just demo --help` lists the pages)
demo *args:
    cargo run --release -p ve_demo -- {{args}}

# Generate an app from the template: just new NAME [DIR]
new NAME DIR=".":
    cargo run -q -p ve_template -- new {{NAME}} --out {{DIR}}

# Bring this PC up to main and install the template command (the libraries are not deployed: apps pick up main through their Cargo.toml)
deploy:
    test -z "$(git status --porcelain)" || { echo "local changes, commit or move them first:" >&2; git status --short >&2; exit 1; }
    git pull --ff-only
    just install
    ve_template --version | grep -qF "($(git rev-parse --short HEAD)"
    ve_template --version

# Regenerate ve_theme's emoji fallback font from the current Noto Emoji (OFL): Regular weight, only the code points of emoji-glyphs.txt (THM-14)
emoji-font:
    curl -fsSL -o /tmp/NotoEmoji-var.ttf 'https://github.com/google/fonts/raw/main/ofl/notoemoji/NotoEmoji%5Bwght%5D.ttf'
    uv run --with fonttools python -m fontTools.varLib.instancer /tmp/NotoEmoji-var.ttf wght=400 -o /tmp/NotoEmoji-regular.ttf
    uv run --with fonttools pyftsubset /tmp/NotoEmoji-regular.ttf --unicodes-file=ve_theme/fonts/emoji-glyphs.txt --output-file=ve_theme/fonts/NotoEmoji-subset.ttf --layout-features= --no-hinting --desubroutinize

# Regenerate ve_terminal's symbol fonts without hints (TERM-9): all of a Nerd Fonts release (MIT), the emoji of Noto Emoji and the signs of Noto Sans Symbols 2 (OFL), without U+25FB, egui's sign for a missing glyph
symbol-fonts version="v3.5.1":
    mkdir -p /tmp/ve-symbol-fonts
    curl -fsSL 'https://github.com/ryanoasis/nerd-fonts/releases/download/{{ version }}/NerdFontsSymbolsOnly.tar.xz' | tar -xJ -C /tmp/ve-symbol-fonts
    curl -fsSL -o /tmp/ve-symbol-fonts/emoji-var.ttf 'https://github.com/google/fonts/raw/main/ofl/notoemoji/NotoEmoji%5Bwght%5D.ttf'
    curl -fsSL -o /tmp/ve-symbol-fonts/signs.ttf 'https://github.com/google/fonts/raw/main/ofl/notosanssymbols2/NotoSansSymbols2-Regular.ttf'
    uv run --no-project --with fonttools python -m fontTools.varLib.instancer /tmp/ve-symbol-fonts/emoji-var.ttf wght=400 -o /tmp/ve-symbol-fonts/emoji.ttf
    uv run --no-project --with fonttools pyftsubset /tmp/ve-symbol-fonts/SymbolsNerdFontMono-Regular.ttf --unicodes='*' --output-file=ve_terminal/fonts/SymbolsNerdFontMono.ttf --layout-features= --no-hinting
    uv run --no-project --with fonttools pyftsubset /tmp/ve-symbol-fonts/emoji.ttf --unicodes='U+1F300-1F64F,U+1F680-1F6FF,U+1F900-1F9FF,U+1FA70-1FAFF' --output-file=ve_terminal/fonts/NotoEmoji.ttf --layout-features= --no-hinting --desubroutinize
    uv run --no-project --with fonttools pyftsubset /tmp/ve-symbol-fonts/signs.ttf --unicodes='U+2300-23FF,U+25A0-25FA,U+25FC-27BF,U+2B00-2BFF,U+1F100-1F1FF' --output-file=ve_terminal/fonts/NotoSansSymbols2-subset.ttf --layout-features= --no-hinting --desubroutinize

# The house book kit: Zensical, the code cards and the `vz` command; the first run of a new tag builds its Rust part
book_kit := "vhrd-zensical[zensical] @ git+https://github.com/vhrdtech/vhrd_zensical@v0.12.1"

# Build the style book (style_book/, zensical.toml) into site/: open site/index.html, no server needed
book:
    uv run --no-project --with "{{ book_kit }}" vz check
    uv run --no-project --with "{{ book_kit }}" vz build --name "vhrd_egui style book" -- --strict
    uv run --no-project --with "{{ book_kit }}" vz check --links

# Draw the style book's pictures again after an intended change: look at them before the commit
book-pictures:
    UPDATE_SNAPSHOTS=1 cargo nextest run -p ve_demo style_book
