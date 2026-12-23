# Changelog

All notable changes to marea. Versions apply to every crate in the
workspace together (`marea-auth`, `marea-sync`, `marea-ui`, `marea-cli`).

## Unreleased

### Changed

- **wavesyncdb 0.11.0.** `Cargo.lock` now resolves `wavesyncdb` (still
  `branch = "dev"`, spec unchanged) to `c2601fa` — v0.11.0, "relay optional".
  No marea API changed to make it build.

  > **BREAKING on the wire — upgrade all peers together.** wavesyncdb 0.11
  > rotates relay-facing group identifiers daily. An app built on this marea
  > and an app still on wavesyncdb 0.9 never meet through a relay, a
  > rendezvous server or the mailbox, and nothing reports an error; they
  > just stay apart. LAN (mDNS) and direct connections still work across
  > versions. Deploy relay ≥ 0.5.0 first, then ship every app of a mesh in
  > the same release.

- **`marea new` seeds generated lockfiles with marea's whole `Cargo.lock`.**
  It used to pin a few named crates, which left every `dioxus-*` subcrate
  and `sea-orm-macros` floating. Once sea-orm 2.0 went stable, that broke
  freshly generated projects: `sea-orm-macros 2.0.4` emits
  `ColumnTrait::save_array_as`, which `sea-orm 2.0.0-rc.38` doesn't have.
  Cargo now keeps every locked version and resolves only packages new to
  the project.

### Added

- **`marea-test`**: a testing framework that simulates several devices of
  one account. Each `Device` is a real WaveSyncDB node with its own SQLite
  file; devices sync over loopback. It covers `go_offline` / `go_online`
  (local writes captured while isolated), `restart`, late joiners,
  per-account isolation on a shared topic, `assert_converged`,
  `wait_connected`, `wait_for` / `wait_gone`, writing through app code via
  `Device::handle()`, and `Device::render` / `Screen::wait_for_text` for
  cross-device UI tests. Guide: `docs/testing.md`.

- marea-sync features `ios-lifecycle` (→ `wavesyncdb/dioxus-ios-lifecycle`,
  required on the iOS **app** target and never in a Notification Service
  Extension) and `browser-listener` (→ `wavesyncdb/browser-listener`: native
  peers accept direct WebRTC connections from browser tabs; the app's
  workspace must carry wavesyncdb's `[patch.crates-io]` entry for
  `webrtc-dtls`).
- marea-sync re-exports `use_auto_lifecycle`, `use_app_resume`,
  `use_network_status` and `use_peer_identities`.
- Generated apps resume syncing on foreground and reconnect after network
  changes (`use_auto_lifecycle` in the native `SyncProvider`). iOS app crates
  enable `marea-sync/ios-lifecycle` for that target only.

## v0.1.0

First tagged release: marea-auth, marea-sync, marea-ui (scanner, pairing,
android-back, local-notify, deeplink), the `marea new` scaffolder.
