# Development

## Requirements

Install Rust from `rust-toolchain.toml`, Node 26, and the native image libraries.

macOS:

```shell
brew install nasm ninja jpeg-turbo libheif exiftool
```

Debian or Ubuntu:

```shell
sudo apt-get install -y nasm cmake ninja-build pkg-config libclang-dev \
  libturbojpeg0-dev libheif-dev libimage-exiftool-perl libio-compress-brotli-perl
```

The `export_metadata` test reads every export back with ExifTool 12.50 or newer. On Linux it also
needs the Perl Brotli module to read compressed JPEG XL metadata boxes.

The default backend build includes local AI-mask inference and downloads ONNX Runtime artifacts on
the first build. Use `--no-default-features` to compile the backend without ML routes.

The frontend needs the browser renderer in `web/src/lib/wasm`, which is generated and ignored by
Git. `rust-toolchain.toml` installs the wasm target with the pinned toolchain; the `wasm-bindgen` CLI
must match the version in `Cargo.lock`:

```shell
cargo install wasm-bindgen-cli --locked --version <the wasm-bindgen version in Cargo.lock>
```

`dev.sh` builds it before starting and rebuilds it when `crates/raw-pipeline` or
`crates/web-render` change. Outside `dev.sh`, run `npm run wasm` in `web/`. The script stops and
prints the exact install command when the installed `wasm-bindgen` does not match `Cargo.lock`.
The script builds the `wasm` Cargo profile (fat LTO, one codegen unit), which CI holds to a gzip
size budget; `dev.sh` sets `WASM_PROFILE=release` so watch rebuilds stay fast.

## Run the development servers

Install `cargo-watch` once:

```shell
cargo install cargo-watch --locked
```

Run the watched backend, the watched browser renderer, and the Vite frontend:

```shell
bash dev.sh
```

`dev.sh` runs `npm ci` in `web/` whenever `package-lock.json` is newer than the installed modules,
and stops all three on Ctrl-C. Output lines start with `[api]`, `[wasm]` or `[web]` to name the
process that wrote them. It sets native defaults: the backend listens on
`127.0.0.1:8088`, keeps data in `./data`, reads camera profiles from `crates/backend/assets/dcp`,
and builds into `target/dev-server`. Put overrides in `.env`, which `dev.sh` loads; see
`.env.example`. Vite proxies `/api` to `BIND_ADDR` unless `IMMICH_EDIT_BACKEND` is set.

On macOS, run natively to use Metal. Docker cannot pass Metal through its Linux virtual machine.

## Build

```shell
cd web
npm ci
npm run wasm
npm run build
cd ..
cargo build --workspace
```

To serve the built frontend through the Rust process:

```shell
WEB_DIR=web/build cargo run -p immich-edit-backend
```

## Preview the documentation

```shell
cd docs
npm ci
npm run dev
```

Open `http://localhost:4321/immich-edit/`. Run `npm run build` in `docs/` to verify links and
anchors with `starlight-links-validator`.

## Test changes

Run formatting and clippy for Rust changes:

```shell
cargo fmt
cargo clippy --workspace --lib --bins --tests -- -D warnings
```

Then use the row matching the change:

| Change | Test command |
| --- | --- |
| Backend only | `cargo test -p immich-edit-backend` |
| ML only | `cargo test -p ml` |
| Raw-pipeline plumbing | `cargo test -p raw-pipeline --lib` |
| Render math, shaders, color, masks, geometry, or encode | `cargo test -p raw-pipeline --lib --tests` |
| Browser renderer | `npm run wasm`, then `npx playwright test render-parity client-render` in `web/` |
| Cargo dependencies, profiles, CI, or Dockerfile | `cargo test --workspace --lib --tests` |

A change to Cargo dependencies also runs `cargo deny check` (install with
`cargo install cargo-deny --locked`). CI blocks on its licence, source and ban checks for every
pull request, and on its advisory check for pull requests that change `Cargo.toml`,
`Cargo.lock` or `deny.toml`. A new copyleft dependency needs its own exception in `deny.toml`.

Frontend changes:

```shell
cd web
npm run format
npm run lint
npm run check
npm run test:unit
```

Run focused Playwright specifications for changed user flows. A broad frontend change also runs:

```shell
npm run test:e2e
```

GPU parity tests can skip when no adapter exists. Include local GPU evidence when changing shaders,
GPU pass order, device setup, or CPU/GPU parity behavior.

`e2e/render-parity.spec.ts` runs the wasm renderer in Chromium's WebGPU on two cases under
`web/e2e/fixtures/render/`: `fit`, the whole frame from a base source, and `tile`, a 1:1 region from
a windowed source. Each compares the canvas with `expected.rgb`, the server's native GPU render of the
same edits straight from the RAW, and fails below 50 dB PSNR. SwiftShader measures about 60 dB and
a hardware GPU above 80 dB. Chromium validates WGSL with Tint,
which rejects some code that naga accepts, so run it after any shader change. On
Linux it uses SwiftShader and runs headed, so start it under a display server
(`xvfb-run -a npx playwright test render-parity`): headless Chromium on Linux destroys the WebGPU
device as soon as a canvas context is configured. Set `WEBGPU_SWIFTSHADER=1` to use SwiftShader
elsewhere. When a render change is intended, rebake the fixtures with a GPU:

```shell
BAKE_WEB_PARITY=1 cargo test -p raw-pipeline --test web_parity_fixture
```

`e2e/client-render.spec.ts` opens the editor with the browser renderer on the `fit` source and
asserts that a display slider redraws the canvas with no `/preview` or `/source` request, that at
1:1 a slider tick redraws the tile with no request and a pan posts exactly one tile `/source`, and
that a browser without WebGPU, or one whose renderer fails to load, gets server previews. Other
specs pin the server renderer through `installMocks`; pass `renderer: 'auto'` to opt in.

CI fails when `web_render_bg.wasm` grows past 600 KiB gzipped.

Raw-pipeline integration tests share the `raw-pipeline-testkit` crate for fixture discovery,
synthetic frames, JPEG decoding, and parity metrics. Add a helper to its modules instead of copying
one into a test binary.

Local scratch files under `crates/ml/examples` and `crates/raw-pipeline/examples` are ignored and can
break `--all-targets`. Do not add dependencies only to compile a scratch file.

`docs/src/content/docs/reference/shortcuts.md` is generated from the `KEYBINDS` registry in
`web/src/lib/shortcuts/table.ts`. After changing a shortcut run `npm run docs:shortcuts` in `web/`
instead of editing the page; `npm run test:unit` fails while the page and the registry disagree.

## Fuzz the parsers

`fuzz/` holds libFuzzer targets for every reader of bytes a user controls: DCP profiles, `.cube`
LUTs, watermark PNGs, DNG opcode lists, EXIF, whole-file decode, edit manifests, and the source
and denoise cache formats. It is a separate Cargo workspace with its own `Cargo.lock` and a pinned
nightly toolchain in `fuzz/rust-toolchain.toml`, because the sanitizers need nightly. Give it its
own build directory, never `target/dev-server`:

```shell
cargo install cargo-fuzz --locked
cd fuzz
export CARGO_TARGET_DIR=../target/fuzz
./run.sh 600 exif dcp
```

`run.sh <seconds> [targets...]` builds the corpus from the committed `seeds/` and the repository's
fixtures (`seed.sh`, which uses `exiftool` for the DNG opcode seeds), runs the targets in parallel,
and writes logs to `fuzz/logs/`. With no targets it runs all of them. A crash lands in
`fuzz/artifacts/<target>/`; replay it with `cargo fuzz run -O <target> <file>`. Fix it with a unit
test in the owning crate that rebuilds the failing input, so the regression is caught by
`cargo test` and not only by the fuzzer.

Targets assert more than "no panic": parsed values are finite and sized as declared, a decoded
cache file encodes back to the same bytes, a saved edit manifest saves the same way twice, and the
parsed input renders a small frame on the CPU. A panic inside a third-party crate that our code
catches is allowed; a panic in our own code is a crash even when `catch_unwind` would hide it.

The Fuzz workflow builds every target on pull requests that touch `fuzz/` or `raw-pipeline`, and
runs them weekly for 10 minutes each, keeping the corpus between runs and opening an issue when one
fails.

## Change the product

- Keep raw-pipeline independent from HTTP, Immich, SQLite, and disk orchestration.
- Keep backend pixel work limited to orchestration.
- Use Svelte 5 runes and typed TypeScript without `any`.

Read [architecture](architecture.md) before crossing service boundaries and
[render pipeline](pipeline.md) before changing pixel operations.
