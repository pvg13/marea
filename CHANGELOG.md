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
- **marea-ui — UI kit** (overlays, form controls, form/async helpers):
  - Components: `Modal` and `Sheet` (controlled backdrop + panel,
    `role="dialog"`, `aria-modal`, Escape / backdrop close, optional
    `dismissible: false`), `ConfirmDialog` (`role="alertdialog"`,
    `destructive` and `pending` states — never `window.confirm()`),
    `Field` (label + hint + error, wires `id` / `aria-describedby` /
    `aria-invalid` into the control via `FieldCtx` / `use_field_ctx`),
    `TextArea`, `Select`, `SearchInput`, `Switch`, `SegmentedControl`,
    `Spinner` (`SpinnerSize`) and `CountBadge`. `Input` picks up a
    surrounding `Field`'s wiring; unchanged otherwise.
  - `form`: `Validator` (`required`, `min_len`, `max_len`, `email`,
    `custom`), `FormField` / `use_form_field` (value + touched, error
    derived and hidden until touched), `Form` / `use_form` (`submit`,
    `is_valid`, `dirty`, `reset`).
  - `use_ui_action`: async handler wrapper with reactive `pending()` /
    `error()`, double-submit protection, error toast by default and
    opt-in success toast (`with_success`, `without_error_toast`).
  - `use_persisted(key, init)`: a signal persisted through
    dioxus-sdk-storage's `LocalStorage` (web + native), for app settings.
  - `relative_time` / `relative_time_now` / `relative_time_tag` ("just
    now", "5 min ago", "yesterday", "in 3 days"… in `en` and `es`) and the
    wasm-safe `now_unix_secs`.
  - The showcase gains a **Kit** tab exercising all of the above.

### Fixed (production hardening)

- **Sessions are kept fresh.** `AppShell` refreshes the PocketBase token on
  mount and every hour, renewing in the token's last 2 days, and signs out
  when the server rejects it. Before, nothing ever refreshed, so a week after
  login every authenticated call failed while the app still looked signed
  in. New `AuthState::keep_fresh`.
- **Auth races.** A login, register or refresh that returns after a logout,
  an account switch or a newer token no longer overwrites it (`epoch` guard
  plus `marea_auth::apply_refresh`).
- **HTTP errors are classified.** New `PocketBaseError::Unauthorized`
  (401/403, `is_unauthorized()`) and `PocketBaseError::Http` (5xx, 429,
  non-PocketBase bodies) replace "raw body as message": a proxy's 502 HTML
  no longer shows in the login banner. `status()` is available on every
  error. The enum is now `#[non_exhaustive]`.
- **No secrets in logs.** `AuthSession`'s `Debug` redacts `token` and `psk`,
  and `PocketBaseError::Decode`'s `Display` no longer prints the body.
- **Timeouts.** Native requests time out (10 s connect, 30 s total), and
  `AuthState` reuses one client (connection pool, TLS sessions).
- **Pairing.** Scanned codes are validated (`is_valid_code`) and sent as an
  encoded query parameter, never spliced into the filter. Code generation
  is unbiased (rejection sampling). The phone fills the mailbox
  authenticated (`fill_pairing_mailbox_as`), and the browser verifies the
  handed-over session with the server before signing in. Server rules are
  in `docs/pairing.md`.
- **Toasts** dismiss even when the component that raised them has
  unmounted, and errors use `role="alert"`.
- **Theme toggle** starts in the stored mode instead of always `Light`.
- **Android.** `local-notify` clears pending Java exceptions (a missing
  Kotlin half used to leave a `ClassNotFoundException` pending for the next
  JNI call) and frees its local refs. `android-back` and `deeplink` no
  longer wipe the replacement handler's sender on an account-switch
  remount.
- **Login screen** is a real `<form>` (Enter submits, password managers
  work), with `autocomplete`, `aria-label`s and `role="alert"` on the
  error, and a fast double click no longer sends two requests. Nav links
  carry `aria-current="page"` and no longer collide on duplicate labels.

## v0.1.0

First tagged release: marea-auth, marea-sync, marea-ui (scanner, pairing,
android-back, local-notify, deeplink), the `marea new` scaffolder.
