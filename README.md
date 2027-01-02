# gpui-pass

[![CI](https://github.com/rickycodes/gpui-pass/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/rickycodes/gpui-pass/actions/workflows/ci.yml)
[![Release](https://github.com/rickycodes/gpui-pass/actions/workflows/release.yml/badge.svg?event=push)](https://github.com/rickycodes/gpui-pass/actions/workflows/release.yml)

A Linux desktop app for [pass](https://www.passwordstore.org/) password stores, built with Rust and [GPUI](https://gpui.rs/). Open an existing store or create one with your GnuPG keys. No migration or `pass` CLI required.

[Download for Linux x86_64](https://github.com/rickycodes/gpui-pass/releases/latest) · [Store setup](#store-setup) · [Build from source](#build-from-source) · [Roadmap](ROADMAP.md)

## Quick start

Download `gpui-pass-linux-x86_64.AppImage` from the release linked above, then run it from your downloads folder:

```sh
chmod +x gpui-pass-linux-x86_64.AppImage
./gpui-pass-linux-x86_64.AppImage
```

You need GnuPG 2.2+, graphical pinentry (such as `pinentry-gnome3` or `pinentry-qt`), and Vulkan support under Wayland or X11. CI builds and smoke-tests the Linux x86_64 packages on Ubuntu 22.04 (glibc 2.35). Other Linux distributions may work but are not part of the release checks.

The AppImage bundles the app's detected shared libraries, not your GnuPG setup or graphics drivers. If you prefer the standalone tarball, see the runtime package list below.

<details>
<summary><strong>Register the AppImage launcher and task-switcher icon</strong></summary>
<br>

The AppImage includes a desktop entry and icon, but running it directly doesn't register them. Keep the AppImage in a stable location and run this from the repository root:

```sh
bash scripts/install-appimage-launcher.sh /path/to/gpui-pass-linux-x86_64.AppImage
```

Close any running gpui-pass window and reopen it from the applications menu. Rerun the installer if you move or rename the AppImage.

</details>

<details>
<summary><strong>Standalone tarball dependencies (Ubuntu 24.04)</strong></summary>
<br>

```sh
sudo apt install \
  gnupg pinentry-gnome3 \
  libasound2t64 libfontconfig1 libfreetype6 libssl3t64 \
  libwayland-client0 libx11-xcb1 libxkbcommon-x11-0 libvulkan1
```

Use the graphical pinentry appropriate for your desktop; terminal-only pinentry is not sufficient for normal desktop use. For optional card features, see [YubiKey and OpenPGP smartcards](#yubikey-and-openpgp-smartcards).

</details>

## Store setup

gpui-pass opens your configured store on launch. If setup appears:

- **Use an existing store:** Click **Open existing store** and select its folder.
- **Create a store:** Use **Choose location…** to pick or create an empty folder, then choose a GPG recipient. If there's one choice with an email, gpui-pass fills it in. Otherwise, pick a key from the scrollable list to fill in its fingerprint, or enter an email or key ID manually. Click **Initialize store** to write the new store's `.gpg-id`.

If `PASSWORD_STORE_SIGNING_KEY` is set, setup also writes a detached signature for the new `.gpg-id`. Setup refuses non-empty folders and leaves existing policy files untouched.

Not sure which key to use? Run `gpg --list-secret-keys --keyid-format LONG`. If it lists no key, create or import one with GnuPG first; gpui-pass doesn't manage keys.

<details>
<summary><strong>Remembered locations and command-line overrides</strong></summary>
<br>

The app saves the absolute store path after successful initialization or when you open a store from the folder picker. The config is `$XDG_CONFIG_HOME/gpui-pass/config.toml`, or `~/.config/gpui-pass/config.toml` when `XDG_CONFIG_HOME` is unset.

On launch, `--store` takes precedence over `PASSWORD_STORE_DIR`, then the saved path, then `~/.password-store`. If the saved store is missing, the app returns to setup at that path rather than switching stores.

Switching stores clears the search and cancels pending reveals and copies. Refreshing the current store keeps the search.

During a save, move or duplicate, `Esc` requests cancellation. Wait for the result: a write that already finished stays on disk. If you cancel a generated password save, the app won't copy the password when the result arrives.

On Linux the folder picker tries the desktop portal and falls back to `zenity`. If neither works, pass `--store /path/to/password-store`. GnuPG defaults to `/usr/bin/gpg`; `--gpg` accepts an absolute executable path.

</details>

## Browse, copy, and edit

![Entries view showing fictional demo entries](docs/screenshots/entries.png)

- **Search** full entry paths without decrypting anything. Type `work/email` for a continuous path or `email work` to match both terms in any order. Search ignores case, highlights matches, and temporarily expands matching folders. Clear the query to restore your folder layout.
- **Reveal** a selected entry with `Enter`. Click the revealed text or tab to it to edit. Use `Shift+Enter` for notes. **Save** appears only for unsaved changes. Saving keeps the field editable and restarts the 30-second timer. Copy uses the complete draft and QR code uses its first line.
- **Hide**, `Escape`, or navigating away asks you to keep editing or discard unsaved changes. **Switching windows or letting the 30-second timer expire discards edits without prompting.** Changing the text restarts the timer.
- **Lock** the app with `Ctrl+L`. This hides entry names, clears search and discards unsaved drafts. It doesn't lock other apps or clear the GnuPG agent's cache. Press `Enter` to unlock with a software key or smartcard authorized for the store root. GnuPG may use cached authorization. `Escape` cancels the request and leaves the app locked. Demo mode skips verification.
- **Show QR code** for a selected entry or a generated memorable password. For a hidden entry, the app stays on Entries during decryption. Use Cancel or Escape to stop it. The code opens after unlocking when the app has focus. Entry codes contain only the first line; anyone who sees the QR can read the secret. Codes render locally without external tools, files, or clipboard use, and close on Escape, selection/search changes, refresh, deactivation, or timeout.
- **Copy** the complete entry, including notes, with `Ctrl+Shift+C` without revealing it. The previous clipboard item is restored after 45 seconds by default unless you've copied something else in the meantime.
- **Create** an entry with `Ctrl+N`. The composer opens on **Pass default** and shows the configured password length and character pool before you save. Choose **Manual** to type the contents yourself or **Memorable phrase** to generate text you can edit.
- **Move or rename** an entry by choosing an existing folder or entering a relative destination path. Choosing a folder keeps any new name you typed. Missing folders are created. Matching recipient sets preserve ciphertext; different recipients trigger GnuPG re-encryption before the original is removed. If the source changes during re-encryption, both copies are retained for recovery.
- **Duplicate** creates an independent copy and selects it in the sidebar. Choose a different folder or enter a new name. The original stays in place and existing entries are never overwritten. Matching recipients require no unlock; different recipients may prompt for a PIN or touch to re-encrypt the copy.

To lock automatically after five minutes without input, launch with `GPUI_PASS_LOCK_SECONDS=300`. Automatic locking is off when the value is unset, invalid or zero.

<details>
<summary><strong>More screenshots</strong></summary>
<br>

**New entry**

![New entry with Pass default selected, showing password length and character pool](docs/screenshots/compose.png)

**Card status** (simulated YubiKey details)

![Smartcard status showing a YubiKey 5 NFC, firmware and USB details](docs/screenshots/card-status.png)

</details>

<details>
<summary><strong>Keyboard shortcuts and window controls</strong></summary>
<br>

| Key | Action |
| --- | --- |
| `Ctrl+F` | Focus search and select query |
| `Ctrl+N` | Open the new entry composer |
| `Ctrl+L` | Lock the app |
| `Enter` while locked | Request an unlock through GnuPG |
| `Shift+Enter` | Insert a newline in entry contents |
| `↑` / `↓` | Browse entries or choose a destination folder |
| `←` / `→` | Collapse / expand folders or adjust the word count slider |
| `Enter` | Reveal / hide the selected entry from search or the sidebar |
| `Enter` / `Space` | Activate a focused button or toggle a focused folder |
| `Ctrl+Shift+C` | Copy complete selected entry |
| `Esc` | Hide a secret, cancel a request or return to the previous screen |
| `Ctrl+R` | Refresh store |
| `Tab` / `Shift+Tab` | Move forward / backward through controls. Use arrows within lists. |
| `Ctrl+Q` | Quit |
| `F11` | Toggle fullscreen |

Drag the title bar to move the window or double-click it to toggle fullscreen.

On Linux, screen readers can use AT-SPI to read controls, folder states, and status messages. Entry names, search text, paths, and recipient details are accessible. Decrypted contents and generated passwords stay out of the accessibility tree, even when revealed or displayed as a QR code.

</details>

<details>
<summary><strong>Clipboard, password generation, and write behavior</strong></summary>
<br>

- Set `PASSWORD_STORE_CLIP_TIME` in the desktop launch environment to change the clipboard timeout. Invalid or overflowing values fall back to 45 seconds. Editor-selection copies and generated passwords use the same policy. Normal exit restores a tracked clipboard item if the app still owns it; crashes and forced termination cannot guarantee cleanup.
- **Pass default** generates a password on save and copies it to the clipboard after encryption succeeds. The default is 25 characters drawn from letters, digits and punctuation. Override the length (1–1024) with `PASSWORD_STORE_GENERATED_LENGTH` and the alphabet with `PASSWORD_STORE_CHARACTER_SET`. The alphabet accepts common POSIX classes and safe literal ASCII.
- **Manual** and **Memorable phrase** encrypt the text as entered without copying it. Phrases use the [EFF Short Word List #2](assets/EFF-WORDLIST-LICENSE.md). After a successful save, the composer stays open with cleared fields and **Pass default** selected.
- Saving under an existing name prompts you to confirm replacement. Edits check the encrypted entry's revision and preserve unsaved text on conflict. A per-entry lock coordinates gpui-pass instances, not external writers such as `pass`. The editor accepts up to 16 KiB and 512 lines without silent truncation. Deletion is per entry, not per folder, and does not erase Git history or backups.
- Writes resolve recipients from the nearest `.gpg-id`. If `PASSWORD_STORE_SIGNING_KEY` is set, that file must have a valid detached signature from a configured full fingerprint. `PASSWORD_STORE_KEY` explicitly overrides `.gpg-id` lookup. A detected policy change cancels the write.

</details>

<details>
<summary><strong>Theme configuration</strong></summary>
<br>

Start with [config/theme.example.toml](config/theme.example.toml) and save it to `$XDG_CONFIG_HOME/gpui-pass/theme.toml`, or `~/.config/gpui-pass/theme.toml` when `XDG_CONFIG_HOME` is unset. Missing values inherit the built-in theme; invalid or unknown values cause the app to use the built-in theme instead. Use `#RRGGBB` for colors and `#RRGGBBAA` for translucent `selection`. Spacing and radii are range-checked GPUI logical pixels. Restart the app to apply changes.

Set font families by name, without a size or file path. `ui_font` applies to the interface, including sidebar names. `title_font` applies to page and panel headings, including the selected entry’s title. `mono_font` applies to passwords, input fields, paths, counts and shortcut keys. Choose a fixed-width font for `mono_font`. Password text disables standard ligatures and contextual alternates.

```toml
[typography]
ui_font = "Space Grotesk"
title_font = "Space Grotesk"
mono_font = "JetBrains Mono"
font_size_offset = 1.0

[spacing]
control_vertical = 10.0
control_horizontal = 22.0
```

`font_size_offset` adds 0–3 logical pixels to the base text sizes without changing line heights. The default offset of `1` gives 15px body text, 14px button labels and 19px passwords.

Standard buttons use `control_vertical` (0–30) above and below the label and `control_horizontal` (0–48) on each side. The defaults give a 40px button: an 18px line, 10px above and below, and two 1px borders. Older themes can still set `control_height`; `control_vertical` takes precedence.

All three defaults are bundled. If a family is unavailable, only that setting falls back to its bundled default. Run `fc-list : family` to find installed names or `gpui-pass --font-licenses` to read the bundled licenses.

</details>

## YubiKey and OpenPGP smartcards

Use your existing GnuPG keyring and agent with `scdaemon` and graphical pinentry. Complete PIN entry in the system prompt and touch the key if it blinks. The app doesn't handle PINs or change your agent's policy. Unplugging a card doesn't hide already revealed content; the normal hide rules still apply.

If USB detects your YubiKey but GnuPG repeatedly returns no card details, **Card status** shows a warning and keeps retrying. The app checks again before decryption. Seeing a model name or a successful **Verify Device** result does not mean GnuPG can use the key.

If GnuPG still can't see the required card, cancel any repeating insertion prompt, reconnect the key and run `gpg --card-status` before retrying. The app never restarts your GnuPG agent.

<details>
<summary><strong>Smartcard dependencies and optional YubiKey features</strong></summary>
<br>

On Ubuntu:

```sh
sudo apt install scdaemon
# Optional: YubiKey model details and local Verify Device
sudo apt install python3-yubikey-manager python3-fido2 python3-cryptography
```

The app inherits `GNUPGHOME` and the existing `gpg-agent` and `scdaemon` configuration. It uses GnuPG's smartcard path without requiring `pcscd`. Follow your distribution's USB permissions guidance if the card is inaccessible. Device/card watching uses `udevadm` and `gpg-connect-agent`.

With the optional Python helpers and FIDO HID access, the card view can show YubiKey model, firmware, form factor, and USB location without showing the serial number. Other cards use GnuPG-reported details.

**Verify Device** uses a fresh FIDO U2F challenge and checks the certificate chain against [bundled Yubico roots](assets/YUBICO-ATTESTATION.md). It needs Linux, OpenSSL 3, and a U2F-capable FIDO HID device. It doesn't use PC/SC, make a network request, or ask for a PIN. Temporary credential data is discarded; unplugging or cancelling discards the result. FIDO2-only devices report that verification is unsupported.

See [GnuPG's smartcard documentation](https://www.gnupg.org/documentation/manuals/gnupg/gpg_002dcard.html) and the [security boundary](SECURITY.md) for PIN and touch behavior.

</details>

<details>
<summary><strong>Diagnostics and rendering performance</strong></summary>
<br>

The startup output prints the diagnostics log path: `$XDG_STATE_HOME/gpui-pass/diagnostics.log`, or `~/.local/state/gpui-pass/diagnostics.log` when `XDG_STATE_HOME` is unset. Set `GPUI_PASS_LOG` to override it. Events also appear on stderr. The log includes renderer and card-operation timing, numeric errors and retry decisions; it excludes entry contents, PINs, card serials, key fingerprints, and raw subprocess output. It rotates at 1 MiB, retaining one previous file.

For a failed unlock or save, look for `operation.failed`. Match `id` and `pid` to `operation.start` to identify the request. The result includes the operation kind, elapsed milliseconds, a fixed error label and the latest detected card and USB state. `gpg_error`, `gpg_failure`, `recipient_reason` and `last_card_event` appear only when reported. A connected card doesn't guarantee that GnuPG can use the required key. A successful operation records `operation.success`; cancellation records `operation.cancelled`. Copying or showing a QR code from already visible text doesn't launch GnuPG.

Check `renderer.start` in the log for the graphics device GPUI selected. `software=true` means rendering is running on the CPU, as expected with Lavapipe in headless CI. On a desktop, check your graphics drivers if you see `llvmpipe` instead of your GPU.

Launch with `GPUI_PASS_PERF=1 cargo run --manifest-path desktop/Cargo.toml` for five-second samples of renders, timer ticks, and render-tree build time (not layout, paint, or GPU work). An idle entries view should settle to zero renders. Use `--release` to measure the fully optimized build.

</details>

## Build from source

Install current stable Rust (at least 1.95 for the desktop) and the native development packages below. Run these commands from the repository root:

```sh
# Browse fictional entries without using your store or GnuPG
cargo run --manifest-path desktop/Cargo.toml -- --demo

# Preview store setup with ten fictional keys and no writes or GnuPG calls
cargo run --manifest-path desktop/Cargo.toml -- --onboarding-demo

# Open your configured store
cargo run --manifest-path desktop/Cargo.toml
```

<details>
<summary><strong>Native build dependencies and linker troubleshooting</strong></summary>
<br>

Starting set on Ubuntu:

```sh
sudo apt install build-essential clang cmake pkg-config libclang-dev \
  libasound2-dev libfontconfig1-dev libfreetype6-dev libssl-dev \
  libwayland-dev libx11-xcb-dev libxkbcommon-x11-dev libvulkan-dev
```

If the linker can't find `-lxkbcommon-x11`, install `libxkbcommon-x11-dev`; the runtime `.so.0` alone isn't enough. See [Zed's Linux build docs](https://zed.dev/docs/development/linux) for platform requirements.

The desktop uses GPUI 0.3.0 and its wgpu renderer with both Wayland and X11 enabled.

If you install a locally built `gpui-pass` on the desktop session's `PATH`, register its launcher and icon from the repository root:

```sh
install -Dm644 packaging/dev.gpui-pass.desktop \
  "$HOME/.local/share/applications/dev.gpui-pass.desktop"
install -Dm644 assets/gpui-pass.svg \
  "$HOME/.local/share/icons/hicolor/scalable/apps/gpui-pass.svg"
```

</details>

## Project reference

See the [security boundary](SECURITY.md) for guarantees and limitations, and the [roadmap](ROADMAP.md) for tested workflows and future platform work.

<details>
<summary><strong>Store compatibility and project layout</strong></summary>
<br>

Existing stores need no migration, database, recipient changes, or new entry schema. The app uses your normal keyring and agent but ignores `gpg.conf` to prevent plaintext redirection. It doesn't run extensions, accept `PASSWORD_STORE_GPG_OPTS`, or handle Git sync or commits.

The reader omits symlinks, multiply linked files, and unsupported paths and filenames. It caps decrypted text at 1 MiB, entry count at 50,000, directory nodes at 100,000, and depth at 32 levels. The visual preview shows up to 16 KiB without splitting UTF-8 characters. Copy still includes the complete entry.

The `src/` backend handles store access, GnuPG, secret storage, and the reveal lifecycle. It's a separate Cargo package from the `desktop/` GPUI client, so backend tests don't require GPUI. Both packages have lockfiles. Secure file access and subprocess I/O use Unix APIs through `rustix`; non-Unix access fails closed. macOS, native Windows, and WSL are not currently supported.

</details>

<details>
<summary><strong>Local checks and CI</strong></summary>
<br>

GitHub Actions selects checks by changed area. Use `workflow_dispatch` to run all checks, including the Python helper tests and the disposable `pass`/GnuPG integration fixture. Compiler and Clippy warnings, including dependency future-incompatibility warnings, fail CI.

```sh
cargo test --locked
bash scripts/check-rust-warnings.sh
bash scripts/check-rust-warnings.sh --manifest-path desktop/Cargo.toml
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all --check
cargo fmt --manifest-path desktop/Cargo.toml --all --check
rustfmt --edition 2024 --check desktop/src/tests/*.rs  # Tests loaded via include!
cargo build --manifest-path desktop/Cargo.toml
cargo clippy --manifest-path desktop/Cargo.toml --all-targets -- -D warnings

cargo install deslop-please --version '=0.3.0' --locked
deslop-please --lang rust
(cd desktop && deslop-please --lang rust)

# Exercise demo, onboarding and a disposable encrypted store over AT-SPI in Xvfb.
# Ubuntu: at-spi2-core dbus gir1.2-atspi-2.0 python3-dbus python3-gi
#         gnupg mesa-vulkan-drivers xauth xdotool xvfb
bash scripts/test-accessibility.sh

# X11 frame transitions (also requires python3-xlib)
bash scripts/test-accessibility.sh window_frame

# Requires gpg, gpg-agent, pass, and Python 3; uses disposable keys and store
bash scripts/test-pass-compat.sh
```

The fixture creates root and nested multi-recipient entries with `pass`, checks exact multiline plaintext in Rust and unchanged ciphertext, then stops its own agent and removes its temporary store. Use `--demo` for a visual smoke check with fictional data.

</details>

<details>
<summary><strong>Verify downloaded releases</strong></summary>
<br>

Both Linux packages have a `.sha256` checksum and GitHub provenance attestation. With the GitHub CLI, verify the AppImage's build origin (or substitute the tarball filename):

```sh
gh attestation verify gpui-pass-linux-x86_64.AppImage --repo rickycodes/gpui-pass
```

To verify checksums and smoke-test the packages locally, run the corresponding script with `xvfb-run` and Mesa software Vulkan installed:

```sh
bash scripts/verify-appimage.sh \
  gpui-pass-linux-x86_64.AppImage gpui-pass-linux-x86_64.AppImage.sha256
bash scripts/verify-release.sh \
  gpui-pass-linux-x86_64.tar.gz gpui-pass-linux-x86_64.tar.gz.sha256
```

On headless machines, point `VK_ICD_FILENAMES` to the installed Mesa software Vulkan manifest in `/usr/share/vulkan/icd.d/`: `lvp_icd.x86_64.json` on Ubuntu 22.04 or `lvp_icd.json` on Ubuntu 24.04.

</details>

<details>
<summary><strong>Package and publish a release</strong></summary>
<br>

To test AppImage packaging locally, run the same commands as CI from the repository root on Ubuntu 22.04:

```sh
cargo build --release --locked --manifest-path desktop/Cargo.toml
bash scripts/package-appimage.sh
```

The script uses `curl`, `sha256sum`, and `file`. It checks pinned tool checksums even when cached and runs `--help` on the AppImage in `dist/`. Set `APPIMAGE_TOOLS_DIR` to a fresh directory to exercise tool downloads.

Run `scripts/prepare-release.sh vMAJOR.MINOR.PATCH` from a clean tracked worktree. It updates both manifests and lockfiles, checks their versions, and creates `chore(release): prepare vMAJOR.MINOR.PATCH`. It refuses tracked changes and existing local tags.

- **GitHub UI:** Run the **Release** workflow at the prepared commit with the same tag as `release_tag`.
- **Tag push:** Create a signed annotated tag at that commit (`git tag -s vX.Y.Z -m "Release vX.Y.Z"`), inspect it with `git show --show-signature`, and push it. GitHub must report the signature as verified. Unsigned or lightweight tags are rejected.

CI checks that the manifests and lockfiles match the tag without modifying the commit. The UI path refuses an existing remote tag. The workflow publishes only after artifact verification.

</details>

## AI disclosure

AI tools are used to assist with development and documentation. The maintainer is responsible for reviewing and maintaining the project.

## License

The project is licensed under the [MIT License](LICENSE). Third-party components and bundled assets may have separate license terms; retain their notices.

Interface icons are bundled from [Lucide 0.468.0](https://github.com/lucide-icons/lucide/tree/0.468.0/icons). See the [icon license](assets/lucide/LICENSE) or run `gpui-pass --icon-license`.
