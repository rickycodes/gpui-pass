# Roadmap

The latest published release is [v1.3.0](https://github.com/rickycodes/gpui-pass/releases/tag/v1.3.0). See the [README](README.md) for setup and usage.

## Unreleased

### Interface

- Copy, Reveal and QR code sit above Move, Duplicate and Delete.
  Unavailable actions stay in place during an unlock or copy. Delete stays
  with the other file actions and uses red text to distinguish it.
- Edit revealed text directly. **Save** replaces the file actions until
  the text matches the original. Hide and navigation ask before discarding
  edits inline; timeout, lock and window deactivation still clear them.
- Long entries scroll inside the password preview so Reveal and Hide stay
  in the same place. The larger mask dots line up with the first line of text.
- A thin accent line draws down the left edge of the selected sidebar entry.
  The keyboard and mouse use the same folder controls. Repeated left or right
  presses no longer rebuild the list when the folder is already closed or open.
- The sidebar uses a shorter search prompt. An empty store offers **New entry**;
  a search with no matches suggests trying another search.
- The **DEMO** badge stays at the right of the footer, including while the
  clipboard countdown or a notification is showing.
- The composer groups its three modes in a segmented control and keeps the
  save button in place when switching modes. Move and Duplicate share a
  simpler destination picker.
- Requesting a QR code for a hidden entry keeps the entry visible and its
  contents masked until decryption succeeds. Long titles truncate so the
  code and Cancel button fit in compact windows.
- The titlebar, sidebar, dialogs and entry controls share spacing, typography,
  icons, borders and focus treatments.

### Typography and localization

- The interface uses Space Grotesk with semibold headings and JetBrains Mono
  for fixed-width text. Sofia Sans Extra Condensed remains available as a bundled alternative.
  Override them with `ui_font`, `title_font` and `mono_font` under
  `[typography]`. Passwords display without standard ligatures or contextual alternates.
- Text is 1px larger and buttons have more horizontal padding. Themes can
  adjust `typography.font_size_offset`, `spacing.control_vertical` and
  `spacing.control_horizontal` independently.
- Window titles, shortcut labels, accessibility announcements, CLI help
  and configuration errors use the English Fluent catalog.
- The onboarding key picker now uses the singular form when only one
  GPG key is available.

### Store operations and recovery

- Interrupted setup leaves the recipient field editable. Opening an empty
  store reports unsafe `.gpg-id` files, and copying a hidden entry reports
  a missing GnuPG executable separately from a missing store.
- Deleting an entry warns if the filesystem cannot confirm the directory
  change. Card monitoring retries if a watcher disconnects unexpectedly.
- Switching stores clears the previous search and cancels pending entry
  requests. Refresh keeps the search. Neither action discards an active edit.
- Cancel and Escape wait for pending writes to report their outcome. A
  completed save still appears in the store, but a cancellation request
  prevents automatic copying of the generated password.

### Maintenance and verification

- Theme colors, defaults and accepted configuration keys now come from one
  palette. Existing theme files use the same names and color formats.
- The composer and setup screen share a window layout. The recipient menu
  stays outside the scrolling form so it can open above or below its button.
- Shared dimensions now cover form heights, badges and default corner radii.
  Before-and-after screenshots matched for the entry list, Move dialog,
  recipient picker and all three word counts in the phrase generator.
- Navigation tests cover nested folder selection and repeated arrow keys.
  QR lifecycle tests now run in their own module.
- The local X11 visual check covered 20 states at 940×640 and 1120×780 with
  default and maximum font sizes.

## Next maintenance priorities

- Make it clear when a password preview has more content below the fold.
  Keep the actions stationary and avoid an indicator when the entry fits.
- Automate the visual checks in CI with fictional entries and disposable
  stores. Check for clipping and shifting controls during reveal,
  cancellation and recovery.
- Review repeated cancellation and subprocess I/O handling in the GnuPG
  backend. Preserve bounded reads, prompt cancellation and child cleanup
  on every exit path.
- [Verify YubiKey use alongside Git signing](#gnupg-smart-card-reliability-and-coexistence)
  on real hardware.

## Cargo feature audit (Linux, GPUI 0.3.0)

No direct feature could be removed to shrink the Linux build without losing
functionality. The core uses `rustix` for filesystem and process operations
and `zeroize`'s `alloc` feature for secret buffers. The desktop reads and
writes TOML, so it needs both `parse` and `display`.

Keep Wayland and X11 enabled on both `gpui` and `gpui_platform`. GPUI selects
the display server; the platform crate supplies the backends. The Linux
backend forwards `gpui/wayland` but not `gpui/x11`. Only the desktop
dev-dependency enables GPUI's `test-support`.

On the next GPUI upgrade, check whether its `image` codecs have become
optional. GPUI currently requests them directly, so disabling defaults in
this app cannot remove them. Trace their source with
`cargo tree --locked --manifest-path desktop/Cargo.toml -e features,no-dev -i image`.

## v1.3.0 (released)

- Upgraded to GPUI 0.3 and removed the vendored patches.
- Rendering reuses plain Fluent labels instead of copying them on every frame.
- The sidebar and onboarding GPG key menu use the same damped spring
  for wheel and trackpad scrolling.
  Keyboard navigation and search still jump directly to the selected row.
- Clipboard ownership checks no longer make an extra copy of the password.
- Buttons, navigation and lists show focus highlights during keyboard
  navigation. Text fields keep their focus border after a mouse click.
- The onboarding GPG key menu opens above its button when it won’t fit
  below and stays within the window.
- Store loading now updates the entry list as soon as the scan finishes.
  Switching stores discards the previous scan’s results.
- The loading spinner runs at up to 30 FPS to reduce rendering work.
- Setup shows GPG recipient suggestions as soon as they’re ready without
  overwriting typed recipients. Leaving setup stops the key lookup.
- Linux wakes directly for store changes and YubiKey hotplug. Idle windows
  check less often while keeping the short USB removal fallback and the
  existing lock, reveal, QR and clipboard timeouts.
- Single-line inputs use the displayed text for cursor placement, mouse
  clicks and IME positioning. Moving the caret no longer shifts the text.
- Linux screen readers can identify controls, navigate folders, and read
  confirmations and status changes. The accessibility tree excludes entry
  contents, generated passwords, and QR payloads.

## v1.2.0 (released)

- Lock the app with `Ctrl+L` or opt into idle locking with `GPUI_PASS_LOCK_SECONDS`. Unlock with a GnuPG software key or smartcard authorized for the store root.
- Duplicate entries without overwriting a destination. Reuse ciphertext for matching recipients and re-encrypt when recipients differ.
- Highlight search terms across folder and entry names. Search includes collapsed folders and restores the previous layout when cleared.
- Navigate by keyboard, keep focus inside confirmations and return focus to the original control on dismissal.
- Open the composer in **Pass default** mode and show the configured password length and character pool before saving.
- Distinguish a connected YubiKey from one GnuPG can use. Show troubleshooting guidance while retrying.

## v1.0.0 scope (released)

- Linux desktop, using the user's existing GnuPG keyring, `gpg-agent`, and optional OpenPGP smartcard/YubiKey.
- Existing `pass` store format and commands remain usable alongside the app.
- Local store operations: initialize, browse, search, reveal, copy, edit, delete, generate, and create entries.
- Current built-in visual design and theme configuration. English (`en-US`) is the supported v1 language; the Fluent setup can make later translation possible without making translation a release gate.
- Optimized Linux x86_64 release artifact, checksum, installation instructions, and CI checks.

Git integration, remote sync, cross-platform support, key management, and additional credential-management features are outside the v1 target.

## Existing capabilities through v1.1.0

- Group entries by their existing store folders in an expandable sidebar.
- Copy a hidden entry without displaying it; if already revealed, reuse the
  in-memory contents. `PASSWORD_STORE_CLIP_TIME` controls the timeout (45
  seconds by default); restore the previous clipboard only while the app still
  owns it, and show the countdown.
- Create entries in one composer with manual input, Pass default
  (pass-compatible random password generated on save), and Memorable phrase
  (editable generated content); manual and memorable text is encrypted exactly
  as entered. Successful replacement clears the composer before encryption
  completes; the composer stays open for the next entry.
- Edit and delete individual entries. The editor is bounded and preserves supported text exactly. Revision checks, explicit conflict choices, and a per-entry lock protect app writes; other store writers do not participate in that lock and may still race the final check and rename.
- Move or rename an entry by choosing an existing folder or entering a relative destination path; create missing folders as needed. Preserve ciphertext when recipient IDs match; otherwise decrypt and re-encrypt for the destination before removing the source. If the source revision changes during re-encryption, retain both copies for recovery.
- Use the existing GnuPG agent and card flow, show operation feedback in a shared notification bar, and report card status. YubiKey model and verification support are available where dependencies and hardware permit.
- Load the English source catalog from Fluent.
- Share titlebar and window-control construction across the main and create
  views; input hit testing and IME cursor placement use measured GPUI text
  layout rather than a fixed character advance.
- Publish the Linux x86_64 AppImage and standalone tarball with SHA-256 checksums.
  GitHub Actions builds and smoke-tests both on Ubuntu 22.04 (glibc 2.35).
- Initialize a new pass-compatible store from existing GPG recipient IDs through
  one onboarding surface. Missing stores open onboarding; valid stores bypass it.
  The same flow is available as a non-destructive `--onboarding-demo` preview.
- Watch stores for external changes, debounce filesystem events, and refresh the
  entry list without losing selection. Hide revealed secrets or flag edit
  conflicts when the selected ciphertext changes. Retain periodic recovery
  scans and test the watcher-to-app refresh path end to end.
- Render QR codes locally for selected entries and generated memorable
  passwords. Entry codes contain only the first line; views expire with their
  source or after 60 seconds and never export plaintext.

## v1.0.0 verification record

The v1 acceptance and release checks are complete:

- [x] The disposable compatibility fixture verified that initialized stores
  work with `pass`, preserve existing entries, and support detached recipient
  signatures.
- [x] Onboarding, non-destructive preview mode, empty-store creation,
  existing-store loading, non-empty-target protection, and signed initialization
  were exercised.
- [x] Real-store workflows and YubiKey hardware behavior were exercised by the
  maintainer, including reveal, hidden copy, PIN/touch, retry, and verification.
- [x] GUI checks covered normal and compact sizes, themes, search, keyboard
  navigation, empty/no-results states, and styled GnuPG errors.
- [x] CI checks, release artifact installation, checksum verification,
  headless GUI launch, and published provenance verification passed.
- [x] README and security documentation describe the tested Ubuntu 24.04
  x86_64 baseline and known limits.

Manual validation reflects the maintainer's hardware and Linux setup; it is not
a claim of coverage across all distributions or devices.

## Post-v1 backlog

These are future improvements, not commitments or release blockers.

### Search and folder ideas

- Evaluate optional fuzzy matching alongside literal path search.
- Revisit expand/collapse all and breadcrumbs for deeply nested folders.

### GnuPG smart-card reliability and coexistence

On Linux, the app uses udev/USB presence for YubiKey hotplug and does not start
the persistent GnuPG `SCD DEVINFO --watch` process. It runs a bounded
`--card-status all` probe at startup and when a YubiKey appears. If USB still
sees the key but GnuPG returns no details, the app keeps retrying, backing
off to one probe every three seconds.
Generic CCID-reader card insertion/removal is not observed live, so its
displayed status can remain stale until the next check. This trades live
generic-reader status for reduced contention with external GnuPG operations.

After four unsuccessful probes, Card status distinguishes USB detection
from GnuPG readiness and suggests `gpg --card-status`. Background retries
continue until recovery or removal. Optional HID metadata does not require
a successful GnuPG probe. Diagnostics distinguish empty responses, failures,
and timeouts without recording raw output or device identifiers.

After repeated USB/GnuPG mismatches, decryption now rescans readers and
checks for card-only recipients before prompting. Repeated explicit insertion
requests stop the operation. Some agents handle prompts internally without
reporting insertion requests; normal PIN retries are not treated as card errors.

Remaining hardware validation:

- Verify coexistence with Git signing, including repeated insert/remove and
  concurrent app/external GnuPG workflows.
- Investigate cases where USB sees the YubiKey but `gpg --card-status all`
  repeatedly exits successfully with no output, even across app restarts.
  Before reseating the key, check for reader contention. With other smartcard
  operations idle, try `gpgconf --kill scdaemon` followed by `gpg --card-status`.
  Verify whether this consistently restores both card detection and Reveal.
- Aim for automatic recovery without a new button or a second click on
  Reveal. If the card becomes ready within a bounded wait, continue the
  original request only if it is still current. Respect cancellation, lock
  and selection changes. If recovery fails, show the existing error. Never
  restart shared daemons automatically or repeat PIN prompts.

### Post-quantum OpenPGP readiness

Explore [RFC 9980](https://www.rfc-editor.org/rfc/rfc9980.html) for existing
`pass` stores. Start with entry encryption: someone who saves ciphertext
today may be able to decrypt it later. Evaluate signatures on `.gpg-id`
separately. Changing OpenPGP implementations alone protects neither.

- Test [GnuPG’s `--allow-9980` mode](https://lists.gnupg.org/pipermail/gnupg-announce/2026q3/000516.html)
  first. Distinguish it from GnuPG’s earlier LibrePGP Kyber support. Keep
  the current GnuPG baseline for existing stores.
- Evaluate [Sequoia PGP](https://sequoia-pgp.org/blog/2025/11/15/202511-post-quantum-cryptography/)
  as another OpenPGP implementation for the same `.gpg` files, not a new
  store format. Verify support in the specific build, including key access,
  agent and smartcard workflows.
- Use disposable stores to test encryption and decryption in both directions
  with the app and `pass`. Check nested `.gpg-id` policies, mixed recipients
  and older clients. If post-quantum protection is required, stop before
  writing if any recipient would get a classical-only copy of the session key.
- Make migration explicit. Check that every device can read the new format,
  require a recoverable backup and verify re-encrypted entries before cutover.
  Re-encryption cannot protect earlier copies in Git history or backups.
  Rotate credentials that may still be recoverable from those copies.

### YubiKey setup and store migration

This is a post-v1 feature. V1 consumes an existing GnuPG/YubiKey setup and does
not create, import, transfer, or provision private keys or PIN policy.
Any future workflow must make the distinction between hardware verification,
GnuPG readiness, and store migration explicit.

- Start with a read-only readiness wizard covering card detection, reader
  access, GnuPG support, key slots, PIN retry state, and agent configuration.
- Add guided migration to an already-existing card-backed key: require a
  recoverable backup, add the recipient to `.gpg-id`, re-encrypt entries,
  verify decrypt/reveal, and retain an explicit rollback path before removing
  the old recipient.
- Consider optional key generation directly on the card only after the
  readiness and migration workflows are safe; delegate PIN and touch policy
  to GnuPG/pinentry.
- Never make key generation, private-key transfer, recipient-policy changes,
  or loss of the previous recipient an implicit one-click action.

### Manual store backup and restore

This is an after-v1, non-blocking feature. It will provide an explicit
export/import workflow for encrypted store entries, independent of Git or sync.
The initial format is intentionally not a complete clone of a `pass` store.

- Use a versioned `.tar.gz` containing `manifest.toml` and a
  `password-store/` tree. Backwards compatibility with existing personal
  scripts is not a requirement.
- Include only non-hidden regular files and directories under the store.
  Exclude all dotfiles and dot-directories, including `.gpg-id`, `.git`, and
  `.extensions`, for the initial version. Preserve encrypted file bytes and
  relative paths. Restore must warn that recipient policy metadata was omitted
  and that writes require the user to re-establish `.gpg-id` or
  `PASSWORD_STORE_KEY`.
- Make public-key export, private-key export, and ownertrust export separate
  explicit choices. Ownertrust affects the user's GnuPG trust database and may
  be useful even when keys are already present; importing it must have its own
  warning and result.
- Leave archive encryption out of the initial version. Exported archives still
  receive restrictive local permissions and a clear warning that key-bearing
  archives are sensitive.
- Validate archive paths, file types, size, manifest version, and contents
  before any store or GnuPG changes. Reject traversal, links, device files,
  unexpected dotfiles, and malformed or incomplete archives.
- Preview the restore target and conflicts. Restore into a new or empty
  location by default; require a deliberate, recoverable action before
  replacing anything.
- Stage and install the store before importing optional keys or ownertrust,
  then report each import result independently. Do not claim a transactional
  rollback for GnuPG changes.
- Add tests for malformed archives, traversal and link entries, dotfile
  exclusion, partial failures, existing destinations, optional key/ownertrust
  components, and round-trip preservation.

### Additional after-v1 follow-ups

- Add maintained translations beyond `en-US` and select the catalog from the system locale.
- Generator profiles by folder and named store profiles.
- Credential rotation sessions, hand-typing view, quick-copy fields, and local TOTP.
- Export a single entry to another recipient and local links that open a selected entry.
- Bulk selection and explicit multi-entry operations such as delete, export, or recipient-policy-aware re-encryption.
- Entry history and diff viewing when local history is available, without
  making Git management part of the application.
- Desktop integration beyond local links, such as launcher actions and optional
  tray or quick-copy workflows.
- Investigate macOS support; evaluate Windows only after reviewing safe file and subprocess handling.
- Favorites and recent entries, storing only entry paths in local app state and
  never caching decrypted contents.

### Broader Linux distribution support

The current build baseline is Ubuntu 22.04 x86_64. Broader support needs testing:

- Define supported distro families, minimum glibc, CPU architectures, desktop
  sessions, and host graphics requirements.
- Check that new dependencies stay compatible with the glibc 2.35 baseline.
- Compare the AppImage and tarball with distro-native packages and Flatpak for portability and maintenance cost.
- Test the desktop portal folder picker and Zenity fallback across desktop environments. Consider `kdialog` or a user override if those leave gaps.
- Test installation and normal workflows across representative Debian/Ubuntu,
  Fedora, and Arch environments under both X11 and Wayland where supported.
- Keep GnuPG, graphical pinentry, YubiKey permissions, Vulkan drivers, and
  desktop portals explicit as host requirements rather than hiding them behind
  unsupported bundling.

## Ideas to revisit

These are exploratory and not current targets:

- Extract read-only USB/udev CCID detection into a standalone FOSS crate after checking existing Rust crates and defining a useful, narrow API. It must not open PC/SC or take over GnuPG card access.
- Search decrypted entry contents, only with clear opt-in behavior and a reviewed secret-lifetime model.
- Support GnuPG/pass and Age/Passage as distinct store backends, selected when
  opening or creating a store. Preserve each format's file and recipient
  conventions; treat migration between them as a separate, explicit workflow.

## v1 scope boundaries

These items were deliberately excluded from v1; relevant follow-ups are listed
above:

- Git history management, remotes, push/pull, or automatic synchronization.
- Automatic cloud backup or synchronization.
- Managing, creating, rotating, or provisioning GPG keys and smartcards.
- Windows or macOS release support.
- Full localization beyond the maintained English catalog.
