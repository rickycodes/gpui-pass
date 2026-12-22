# Repository Guidelines

## Project Overview

`gpui-pass` is a Linux desktop UI for existing [`pass`](https://www.passwordstore.org/) password stores. It uses GnuPG directly and does not require the `pass` CLI for normal app operations. The root Rust crate implements the secure store/GPG core; `desktop/` contains the GPUI app. There is no network-backed store flow.

## Architecture & Data Flow

- `desktop/src/main.rs` starts `gpui_pass::run()`; `desktop/src/lib.rs` parses options and initializes the app/window.
- Desktop app state, operations, input handling, and views live under `desktop/src/`. App operations call the synchronous core API in the root crate.
- The core exposes store, GPG, secret, session, password-generation, and operation-status APIs from `src/lib.rs`. `Store` reads and mutates encrypted entries; GPG subprocesses decrypt/encrypt them. UI-facing work uses the core's cancellation/progress types and background-operation patterns rather than adding an async runtime to the core.
- `Session` owns selection and short-lived reveal state. Keep plaintext within `Secret`/session boundaries and preserve cancellation and stale-result checks when changing async UI flows.
- Core store access is deliberately hardened: canonical root handles, relative operations, link/type checks, bounded reads/traversal, and conflict checks protect file operations. Do not replace these with unchecked path joins or overwrite-on-conflict behavior.

## Key Directories

- `src/` — `gpui-pass-core`: store, GPG/crypto, policy, session, generation, and hardening.
- `tests/` — core integration tests, including the opt-in `pass` compatibility test.
- `desktop/src/app/`, `desktop/src/views/`, `desktop/src/ui/`, `desktop/src/input/` — application operations/state, screens, shared UI, and input controls.
- `desktop/tests/` — Python helper tests; Rust desktop tests are colocated with Rust modules.
- `scripts/` — warning checks, compatibility tests, release/version helpers, and AppImage/release packaging and verification.
- `.github/workflows/` — CI and release automation. `README.md` has current setup/runtime instructions; `ROADMAP.md` is the source for future-work status. Historical `docs/application-review*` and `docs/application-cleanup*` documents are not current status guides.

## Development Commands

Run commands from the repository root. These are separate Cargo projects (not one workspace), with separate `Cargo.lock` files; use `--locked` for reproducible checks.

```sh
# Format
cargo fmt --all --check
cargo fmt --manifest-path desktop/Cargo.toml --all --check

# Lint
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --manifest-path desktop/Cargo.toml --all-targets --locked -- -D warnings
deslop-please --lang rust
(cd desktop && deslop-please --lang rust)

# Test
cargo test --locked -- --test-threads=1
cargo test --manifest-path desktop/Cargo.toml --locked
python3 -m pip install -r desktop/requirements-test.txt
python3 -m unittest discover -s desktop/tests -v

# Compiler warnings (fails on warnings)
bash scripts/check-rust-warnings.sh
bash scripts/check-rust-warnings.sh --manifest-path desktop/Cargo.toml

# Run the desktop app
cargo run --manifest-path desktop/Cargo.toml
cargo run --manifest-path desktop/Cargo.toml -- --demo
cargo run --manifest-path desktop/Cargo.toml -- --onboarding-demo
```

For the real `pass`/GnuPG compatibility fixture, run `bash scripts/test-pass-compat.sh`; it creates temporary keys/store and requires Python 3, GnuPG, and `pass`. Release/AppImage packaging and smoke-test scripts are under `scripts/`; headless GUI checks need Xvfb and software Vulkan. See the README and workflow before running release-preparation scripts, which modify version files and create a commit.

## Code Conventions & Common Patterns

- Keep the root core independent of GPUI and UI concerns. Core operations are synchronous; keep desktop presentation and worker coordination in `desktop/`.
- Keep store submodules under `src/store/` and GnuPG submodules under `src/decrypt/`. Both the generator and GPG code use `src/secret.rs`.
- Do not log plaintext, secret-bearing buffers, or raw GPG output. `Secret` is zeroizing, redacts `Debug`, and intentionally does not implement `Clone`/`Display`; preserve those properties. Map failures through the central core error model and allowlisted GPG status events rather than forwarding subprocess diagnostics.
- Invoke GPG with `std::process::Command`, never a shell string. Preserve child cleanup, bounded/nonblocking I/O, and cancellation behavior.
- Keep store mutations atomic and conflict-aware. Recheck entry revision and recipient policy before writes/moves; surface conflicts instead of silently overwriting.
- Prefer cohesive modules and the existing Rust naming/style conventions (`snake_case`, descriptive scenario test names). Rust source must remain `unsafe`-free; the core crate forbids unsafe code.
- UI tests and state changes should preserve session/reveal lifecycle behavior. Add tests for observable security, cancellation, path, and conflict edge cases when changing those behaviors.

## Important Files

- `Cargo.toml`, `Cargo.lock` — core crate and dependency lockfile.
- `desktop/Cargo.toml`, `desktop/Cargo.lock` — desktop app, GPUI dependencies, and separate lockfile.
- `desktop/src/main.rs`, `desktop/src/lib.rs` — app entry point and CLI/window startup.
- `src/lib.rs`, `src/store.rs`, `src/decrypt.rs`, `src/session.rs` — core public API, store, GPG operations, and reveal/session lifecycle.
- `.github/workflows/ci.yml`, `.github/workflows/release.yml` — CI checks and release flow.
- `deny.toml`, `scripts/check-rust-warnings.sh` — dependency policy and warning enforcement.
- `README.md`, `ROADMAP.md` — setup/runtime guidance and current roadmap.

## Runtime/Tooling Preferences

- Use current stable Rust/Cargo (edition 2024; core declares Rust 1.85, desktop 1.95). No Node/Bun package manager is used.
- Python 3 is required for helper scripts/tests. Linux runtime needs GnuPG 2.2+, graphical pinentry, and a working Vulkan/desktop graphics stack; exact distro dependencies and current release baseline are documented in `README.md`.
- Build native dependencies for GPUI are listed in the README and CI workflow. The release artifact is Linux x86_64; do not infer broad cross-distro support from a local build.
- AppImage tooling is fetched and checksum-verified by `scripts/package-appimage.sh`; do not bypass its integrity checks.

## Testing & QA

- CI runs formatting, Clippy with warnings denied, compiler-warning checks, Rust tests, Python helper tests, and an opt-in-style `pass`/GnuPG compatibility job when relevant paths change. A `workflow_dispatch` can run all CI checks; inspect `.github/workflows/ci.yml` for the exact path filters and current matrix.
- Core tests are serialized in CI (`--test-threads=1`) because subprocess-heavy cancellation tests depend on deterministic scheduling.
- There is no configured coverage tool or coverage threshold. Prefer the narrowest relevant test while iterating, then run the affected package checks; run compatibility/release smoke checks for changes to their flows.
- Release artifact verification uses `scripts/verify-release.sh` and `scripts/verify-appimage.sh`; headless GUI smoke tests require Xvfb and Mesa software Vulkan. Never treat a successful compile as proof of a GUI/runtime flow.
