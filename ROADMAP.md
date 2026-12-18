# Roadmap

Version 1.0.0 has been released. This document records the delivered v1 scope and the post-v1 backlog; remaining candidates are not release blockers. There are no target dates.

## v1.0.0 scope (released)

- Linux desktop, using the user's existing GnuPG keyring, `gpg-agent`, and optional OpenPGP smartcard/YubiKey.
- Existing `pass` store format and commands remain usable alongside the app.
- Local store operations: initialize, browse, search, reveal, copy, edit, delete, generate, and create entries.
- Current built-in visual design and theme configuration. English (`en-US`) is the supported v1 language; the Fluent setup can make later translation possible without making translation a release gate.
- Optimized Linux x86_64 release artifact, checksum, installation instructions, and CI checks.

Git integration, remote sync, cross-platform support, key management, and additional credential-management features are outside the v1 target.

## Delivered capabilities

Implemented:

- Group entries by their existing store folders in an expandable sidebar. Search
  remains global and expands matching folder paths; keyboard navigation follows
  visible folders and entries.
- Copy a hidden entry without displaying it; if already revealed, reuse the
  in-memory contents. `PASSWORD_STORE_CLIP_TIME` controls the timeout (45
  seconds by default); restore the previous clipboard only while the app still
  owns it, and show the countdown.
- Create entries in one composer with explicit New (manual), Pass default
  (pass-compatible random password generated on save), and Memorable phrase
  (editable generated content); manual and memorable text is encrypted exactly
  as entered. Successful replacement clears the composer before encryption
  completes; the composer stays open for the next entry.
- Edit and delete individual entries. The editor is bounded and preserves supported text exactly. Revision checks, explicit conflict choices, and a per-entry lock protect app writes; other store writers do not participate in that lock and may still race the final check and rename.
- Move or rename an entry by choosing an existing folder or entering a relative destination path; create missing folders as needed. Preserve ciphertext when recipient IDs match; otherwise decrypt and re-encrypt for the destination before removing the source. If the source revision changes during re-encryption, retain both copies for recovery.
- Use the existing GnuPG agent and card flow, show operation feedback in a shared notification bar, and report card status. YubiKey model and verification support are available where dependencies and hardware permit.
- Load the English source catalog from Fluent. Completing string migration and adding other languages remain post-v1 work.
- Share titlebar and window-control construction across the main and create
  views; input hit testing and IME cursor placement use measured GPUI text
  layout rather than a fixed character advance.
- Build and publish a Linux x86_64 release artifact and checksum through GitHub Actions.
- Document the Ubuntu 24.04 x86_64 release baseline, runtime libraries,
  graphical pinentry, and optional YubiKey dependencies in the README.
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

### Next priorities

1. Distinguish USB presence from GnuPG readiness on the card status screen.
2. Add **Duplicate entry**. Reuse the move workflow's destination picker and
   recipient checks, but always keep the source. Preserve ciphertext when
   recipients match; otherwise re-encrypt for the destination.
3. Improve search across collapsed folders, starting with full-path matching
   and inline match highlighting. Evaluate fuzzy matching separately.
4. Add expand/collapse all and breadcrumbs for deeply nested folders.

### GnuPG smart-card reliability and coexistence

On Linux, the app uses udev/USB presence for YubiKey hotplug and does not start
the persistent GnuPG `SCD DEVINFO --watch` process. It runs a bounded
`--card-status all` probe at startup and when a YubiKey appears. If USB still
sees the key but GnuPG returns no details, the app keeps retrying, backing
off to one probe every three seconds.
Generic CCID-reader card insertion/removal is not observed live, so its
displayed status can remain stale until the next check. This trades live
generic-reader status for reduced contention with external GnuPG operations.

In one observed session, USB detected the key at startup but GnuPG returned
no output for over 30 seconds. The screen stayed on “Loading card details”
until the key was reinserted. The cause is unknown.

- After repeated misses, show that USB detected the key but GnuPG has not
  supplied card details. Suggest checking `gpg --card-status` and clear the
  warning automatically on recovery or removal.
- Show available USB and YubiKey model information without waiting for GnuPG
  where possible. Keep hardware verification distinct from GnuPG readiness.
- Distinguish empty output, command failure, and timeout in diagnostics
  without logging raw output or device identifiers. Never restart the user's
  `gpg-agent` or `scdaemon` automatically.
- Test prolonged misses, recovery without reinsertion, and removal while a
  retry is pending.
- Verify coexistence with Git signing, including repeated insert/remove and
  concurrent app/external GnuPG workflows.

### Code quality and maintainability

The entry operations, text input, entry detail, sidebar scroll, app state,
and card status view cleanups are complete. Treat 300 lines as a guideline;
keep inline tests with their implementation when that makes them easier to follow.

- Separate USB events, probe results, and retry scheduling in
  `desktop/src/security/card_presence.rs` before changing retry behavior.
- Review `src/decrypt.rs` and `desktop/src/lib.rs` for responsibilities that
  can move into existing modules.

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

- Complete the Fluent migration and add maintained translations.
- Generator profiles by folder and named store profiles.
- Credential rotation sessions, hand-typing view, quick-copy fields, and local TOTP.
- Export a single entry to another recipient and local links that open a selected entry.
- Application lock and re-authentication that hide rendered secrets and require
  a fresh GnuPG operation, while documenting that the app cannot purge
  authorization cached by the user's GnuPG agent.
- Bulk selection and explicit multi-entry operations such as delete, export, or recipient-policy-aware re-encryption.
- Entry history and diff viewing when local history is available, without
  making Git management part of the application.
- Complete keyboard tab order for sidebar rows, titlebar actions, buttons, and
  dialogs; add accessibility semantics and screen-reader state announcements.
- Desktop integration beyond local links, such as launcher actions and optional
  tray or quick-copy workflows.
- Investigate macOS support; evaluate Windows only after reviewing safe file and subprocess handling.
- Favorites and recent entries, storing only entry paths in local app state and
  never caching decrypted contents.

### Broader Linux distribution support

Support beyond the Ubuntu 24.04 x86_64 release baseline is a post-v1 candidate:

- Define supported distro families, minimum glibc, CPU architectures, desktop
  sessions, and host graphics requirements.
- Build against the oldest supported glibc baseline so newer symbol versions do
  not make the binary unusable on older distributions.
- Prototype an AppImage alongside the tarball and assess which user-space
  libraries it can bundle versus host requirements such as GnuPG, pinentry,
  GPU drivers, and desktop portals. Compare maintenance and portability with
  distro-native packages and Flatpak before choosing a primary format; keep the
  tarball until the alternative is verified.
- Revisit Linux folder-picker portability: keep the GPUI picker first; if it
  fails, prefer the XDG Desktop Portal FileChooser when available, then use
  command-based fallbacks such as Zenity (GTK) or `kdialog` (KDE). Keep the
  current Zenity fallback until portal support is implemented and tested across
  desktop environments. Add a user override only if automatic selection proves
  insufficient.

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

## v1 release status

Version 1.0.0 is published. The release artifact, checksum, installation,
headless GUI launch, and provenance verification passed. There are no remaining
v1 release gates; future work is tracked in the post-v1 backlog.
