# marea

Shared framework for the Dioxus apps in this ecosystem (MediterraneaDiente,
Ascend, roommates_dx, and everything new). Apps keep their domain — entities,
screens, engines — and take auth, sync conventions, the UI shell and the
component library from here.

## Crates

| Crate | What it owns |
|---|---|
| `marea-auth` | PocketBase client (login/register/refresh, structured field errors), `AuthSession`, Argon2id PSK derivation with per-app domain salt, JWT freshness, QR-pairing crypto (`pairing` feature), Dioxus session hooks (`dioxus` feature) |
| `marea-sync` | The sync kit, cross-target: `SyncConfig` (one `const` declaring locator, topic, registry, relay, node roles, builder hooks), `SyncProvider` (per-account DB or browser relay client → `SyncHandle` context), `use_table::<M>()` → `Table<M>` (live rows + safe `save`/`delete`), `new_id()` (UUIDv7 keys), `use_sync_status()`. Underneath: `DbLocator` (per-app/per-account SQLite locations), `registry_name!`, idempotent `schema::ensure_columns`, the safe CRDT write facades (`SyncDbExt` on `WaveSyncDb`, cross-target `SyncHandleExt` on `SyncHandle`), re-exported `wavesyncdb` |
| `marea-cli` | The `marea new` scaffolder: generates a `domain / data / ui / app-*` workspace from a set of selected options, pins its lockfile to the commits marea was built against, then builds it and runs the architecture gates (see `docs/scaffolding.md`) |
| `marea-test` | Simulated multi-device meshes for tests: real WaveSyncDB nodes on one machine (`Mesh`, `Device`), offline/online, restarts, per-account isolation, convergence assertions, and `Device::render` to watch a screen update from another device's write (see `docs/testing.md`) |
| `marea-ui` | `AppShell` (theme restore, providers, auth gate, uid-keyed subtree), `NavShell` (sidebar ≥768px / bottom tabs, `mobile_only` mode), `LoginScreen`, component library (buttons, cards, rows, pills, `Field` / `Input` / `TextArea` / `Select` / `SearchInput` / `Switch` / `SegmentedControl`, `Modal` / `Sheet` / `ConfirmDialog`, `Spinner`, `CountBadge`, …), form validation (`use_form_field` / `use_form` / `Validator`), `use_ui_action` (pending/error/toast/double-submit for async handlers), `use_persisted` settings, `relative_time` (en/es), toasts, `ThemeCtl`, push-token context, `Locale`, camera scanner (`scanner` feature), QR-pairing screens (`pairing` feature), Android back gesture (`android-back` feature), local scheduled reminders (`local-notify` feature), deeplink delivery (`deeplink` feature) |

## Starting a new app

```sh
cargo install --path crates/marea-cli
marea new ~/Projects/my-app
```

Asks for targets (desktop / android / ios / web), auth, WaveSyncDB, marea
features, styling and repository extras; writes the workspace; then compiles it
and runs the four architecture gates. `docs/scaffolding.md` covers the
generated layout and how to extend the generator.

## How an app plugs in

```toml
# workspace Cargo.toml — specs must be BYTE-IDENTICAL across apps + marea
marea-auth = { git = "https://github.com/pvg13/marea", tag = "v0.2.0", features = ["dioxus"] }
marea-ui   = { git = "https://github.com/pvg13/marea", tag = "v0.2.0" }
marea-sync = { git = "https://github.com/pvg13/marea", tag = "v0.2.0" }
marea-test = { git = "https://github.com/pvg13/marea", tag = "v0.2.0" }  # dev-dependency
# Hacking on marea alongside the app? Use `path = "../marea/crates/<crate>"`
# for ALL of them instead: mixing git and path specs resolves marea twice.
dioxus-sdk-storage = { git = "https://github.com/DioxusLabs/sdk.git", rev = "15525043cadc3c467afb15888ce804bdc9b6a46e" }
wavesyncdb = { git = "https://github.com/pvg13/WaveSyncDB.git", branch = "dev" }
```

```rust
static AUTH: AuthConfig = AuthConfig {
    pocketbase_url: "https://admin.almares.es",
    psk_domain: b"myapp.psk.v1|",            // NEVER change after shipping
    session_storage_key: "myapp_auth_session", // ditto
};

#[component]
fn App() -> Element {
    rsx! {
        document::Stylesheet { href: marea_ui::MAREA_CSS }
        document::Stylesheet { href: asset!("/assets/tokens.css") } // your skin
        AppShell { auth: &AUTH, AuthedApp {} }
    }
}
```

Sync, declared rather than hand-wired (the same code on native and web):

```rust
pub const SYNC: SyncConfig = SyncConfig::new(
    DbLocator::new("MyApp", "my_app.db"), // NEVER change after shipping
    "my-app",                             // topic — ditto
    entities::REGISTRY,                   // registry_name!() in the entity crate
)
.relay("/dns4/relay.example/tcp/443/wss/p2p/12D3Koo…")
.web_store("my-app-web");                // IndexedDB name — ditto

#[component]
fn AuthedApp() -> Element {
    let session = use_auth().session;
    let Some(s) = session() else { return rsx! {} };
    rsx! {
        marea_sync::SyncProvider { config: SYNC, user_id: s.user_id, psk: s.psk,
            Router::<Route> {}
        }
    }
}

// in any screen below it:
let items = marea_sync::use_table::<item::Model>();
let open = items.filter(|r| !r.done);                 // live
spawn(async move { items.save(&row).await });         // safe upsert
```

Theming: define the `--c-*` tokens (see `docs/theme-contract.md`; start from
`crates/marea-ui/assets/tokens.reference.css`). Identical components render
as parchment-olive, teal, or sage purely through that file.

## Rules that keep the mesh working

1. **Duplicate-dep gate**: `wavesyncdb`, `dioxus`, `sea-orm` and
   `dioxus-sdk-storage` must each resolve to exactly one copy. Different git
   specs (branch vs rev) for the same URL resolve twice and break contexts at
   runtime. Check the specific crates rather than expecting `cargo tree -d` to
   be empty — it never is (~86 duplicate leaves come from the dioxus desktop
   stack alone, and none of them matter):

   ```sh
   cargo tree -d | grep -E '^(wavesyncdb|dioxus|sea-orm|dioxus-sdk-storage) v'   # must be empty
   ```

   Specs pin the *source*; the lockfile pins the *commit*. `wavesyncdb` tracks
   a branch, so a project without a lockfile floats to the branch tip and can
   fail to compile against framework code marea has never seen. `marea new`
   pins generated lockfiles to this workspace's resolved revisions.
   wavesyncdb 0.11 is a wire break for relays: 0.9 and 0.11 peers never
   meet through one (see `CHANGELOG.md`), so every app of a mesh upgrades
   in the same release. An app that turns on marea-sync's
   `browser-listener` feature must also copy wavesyncdb's
   `[patch.crates-io] webrtc-dtls` entry into its own workspace.
2. **Compatibility invariants** (per migrated app, locked with tests):
   PSK salt domain + Argon2id params, session storage key + `AuthSession`
   JSON shape, DB paths (`DbLocator` args), schema-registry name, WaveSync
   topic.
3. All writes go through the marea-sync facades — never raw
   `ActiveModel::insert/update`, never upstream `SyncHandle::submit`.
4. Framework rsx uses semantic `marea.css` classes only; app screens can use
   anything (the apps use Tailwind v4 via `dx`).

## Showcase

```sh
cd examples/showcase
dx serve --platform desktop     # or: --platform web --features web --no-default-features
```

Logs in against the real shared PocketBase and exercises every component,
the nav shell, toasts and the theme toggle.

## Migration playbook (Mediterranea / Roommates — pending)

Ascend is migrated (branch `marea-migration`) and is the reference diff.
For the next two:

- **Mediterranea**: `dto` → marea-auth (`psk_domain: b"mediterranea.psk.v1|"`,
  key `"auth_session"`, `pairing` feature for QR login). `pair_web.rs` and the
  scanner are now ported — `ui::pair_web` → `marea_ui::pairing::PairScreen`,
  the `PairBrowserSection` half of `pages::profile::link` →
  `PairDeviceSection`, and `ui::scanner`'s camera core →
  `marea_ui::scanner` (Mediterranea keeps only `ScannerOverlay`'s food-product
  chrome). `ui::back_gesture` → `marea_ui::back_gesture` (`android-back`
  feature) — Mediterranea must delete its own copy, or the two JNI exports
  collide at link time. No framework blockers remain; what's still app-side is
  the iOS App Group data root, `deep_link`, `pull_to_refresh` and `feedback`.
  `ui::sync_ext` → marea-sync `SyncHandleExt`
  (already a byte-compatible port). `session.rs` → `DbLocator("Mediterranea",
  "mediterranea.db")`. Keep household invites app-side on
  `marea_auth::seal_value`.
- **Roommates**: uses its own WaveSyncDB fork on `branch = "main"` — align to
  the shared `dev` branch first. Two-key session storage (`"user"` +
  `"tokens"`) needs a one-time read-old/write-new shim. Group scoping maps to
  `DbLocator::scoped_db_url` + `scoped_topic("roommates", gid)`.
