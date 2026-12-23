//! Bringing sync up: this app's sync *declaration*, and the glue that hands
//! the signed-in account to marea.
//!
//! The bootstrap itself — opening the per-account SQLite file, relay and
//! rendezvous, schema sync, lifecycle hooks on phones, the browser's relay
//! client — lives in `marea_sync::SyncProvider`, the same component on every
//! target. What is left here is what only this app can know: where its data
//! lives, which topic its devices meet on, and which relay they use.
//!
//! Mount [`SyncProvider`] inside the authed subtree; everything below it can
//! use the repositories in `crate::repo`.

use dioxus::prelude::*;
use marea_auth::use_auth;
use marea_sync::{DbLocator, SyncConfig};

/// # Compatibility invariant — permanent once this app ships
///
/// These two strings are where every install's database lives. Change either
/// and existing users' data is orphaned on disk: the app comes up empty, with
/// the old file still sitting there.
pub const LOCATOR: DbLocator = DbLocator::new("{{ app_dir }}", "{{ db_file }}");

/// Gossipsub topic shared by every install of this app — native and web must
/// agree on it, or the two never meet.
///
/// Per-user isolation does **not** come from the topic — it comes from the
/// session passphrase. Peers on the same topic with different passphrases
/// derive incompatible keys and silently ignore each other.
const SYNC_TOPIC: &str = "{{ sync_topic }}";
{% if relay %}
/// Relay used for WAN reachability and discovery (circuit relay and
/// rendezvous in one). Override at build time with `RELAY_QUIC=… cargo build`
/// to point at a local relay.
const RELAY: &str = match option_env!("RELAY_QUIC") {
    Some(v) => v,
    None => "{{ relay }}",
};
{% endif %}
{%- if web %}
/// Relay the browser dials. `wss://` works from a `dx serve` HTTP origin —
/// browsers only block plain `ws://` from an `https://` page. Override at
/// build time with `RELAY_WS=…`, or at runtime with `?relay=<multiaddr>` in
/// the page URL.
const WEB_RELAY: &str = match option_env!("RELAY_WS") {
    Some(v) => v,
    None => "{{ relay }}",
};

/// IndexedDB store name — permanent, like the locator: it scopes the
/// browser's persistent peer identity and its local copy of the data.
const STORE_NAME: &str = "{{ name }}-web";
{% endif %}
/// Everything marea needs to know to sync this app. Node roles for always-on
/// hosts (`.member_relay(true)`, `.mailbox_host(true)`), extra builder
/// settings (`.configure(..)`) and column additions for existing installs
/// (`.after_open(..)`) chain on here.
pub const SYNC: SyncConfig = SyncConfig::new(LOCATOR, SYNC_TOPIC, crate::REGISTRY)
{%- if relay %}
    .relay(RELAY)
{%- endif %}
{%- if web %}
    .web_relay(WEB_RELAY)
    .web_store(STORE_NAME)
{%- endif %};

/// Brings sync up for the signed-in account and provides the `SyncHandle`
/// every repository reads.
///
/// Changing account remounts everything below, so the other account's
/// database is opened rather than the first one reused.
#[component]
pub fn SyncProvider(children: Element) -> Element {
    let auth = use_auth();
    match (auth.session)() {
        Some(session) => rsx! {
            marea_sync::SyncProvider {
                config: SYNC,
                user_id: session.user_id,
                // The account's sync passphrase: every device of this account
                // derives the same key from it.
                psk: session.psk,
                {children}
            }
        },
        // Mounted inside the session gate, so this is only ever a frame.
        None => rsx! {
            div { class: "gate-pending" }
        },
    }
}
