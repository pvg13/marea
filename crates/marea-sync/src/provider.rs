//! [`SyncProvider`]: bring sync up for one signed-in account and provide the
//! `SyncHandle` everything below reads.
//!
//! The same component, with the same props, on every target:
//!
//! - **Native** (desktop, Android, iOS) opens the account's own SQLite file
//!   (`config.locator().user_db_url(user_id)`), joins the gossip topic with
//!   the session PSK as passphrase, applies [`SyncConfig::apply`] (relay +
//!   rendezvous, node roles, iOS mDNS opt-out, the app's `configure` hook),
//!   creates the registry's tables, runs `after_open`, and keeps the engine
//!   alive across app suspend / network changes with `use_auto_lifecycle`.
//! - **Web** connects a `WebSyncClient` through the relay (overridable with
//!   `?relay=<multiaddr>` in the page URL) into the IndexedDB store named by
//!   the config.
//!
//! marea-sync does not know about sessions: the caller passes the user id and
//! PSK (in a marea app, from `marea_auth::use_auth()`), which keeps the crate
//! layering one-way. Changing `user_id` remounts everything below, so an
//! account switch opens the other account's database instead of reusing the
//! first; the old native engine is shut down when its subtree unmounts.

use dioxus::prelude::*;

use crate::SyncConfig;

/// Render slot for a failed bootstrap; receives the error text.
pub type ErrorSlot = Callback<String, Element>;

#[component]
pub fn SyncProvider(
    /// The app's sync declaration — usually a `const`.
    config: SyncConfig,
    /// The signed-in account. Picks the database file natively; changing it
    /// remounts the subtree.
    user_id: String,
    /// The account's sync passphrase (marea-auth's `AuthSession::psk`).
    /// Devices of the same account derive the same key from it; everyone
    /// else on the topic is ignored.
    psk: String,
    /// Shown while the database opens / the relay connects. Defaults to the
    /// plain `gate-pending` marea.css block.
    pending: Option<Element>,
    /// Shown if bootstrap fails. Defaults to a marea.css `empty-state`.
    error: Option<ErrorSlot>,
    children: Element,
) -> Element {
    // A one-element *list*, not a bare keyed child: dioxus 0.7 only consults
    // `key` when diffing a list, so `Bootstrap { key: .. }` as this
    // component's root would be diffed in place and keep the first account's
    // database open (marea-ui's `AppShell` gets away with a bare key only
    // because its keyed node is spliced in as `{content}`, which is a list).
    // Inside a list, a new key unmounts the old subtree and mounts a new one.
    let uid = user_id.clone();
    rsx! {
        for user_id in std::iter::once(uid) {
            Bootstrap {
                key: "{user_id}",
                config,
                user_id: user_id.clone(),
                psk: psk.clone(),
                pending: pending.clone(),
                error,
                {children.clone()}
            }
        }
    }
}

fn render_pending(pending: Option<Element>) -> Element {
    match pending {
        Some(p) => p,
        None => rsx! {
            div { class: "gate-pending" }
        },
    }
}

fn render_error(slot: Option<ErrorSlot>, title: &'static str, msg: String) -> Element {
    match slot {
        Some(slot) => slot.call(msg),
        // Plain markup over marea.css classes rather than marea-ui
        // components: marea-sync sits below the component library.
        None => rsx! {
            div { class: "empty-state",
                div { class: "empty-state__title", "{title}" }
                div { class: "empty-state__desc", "{msg}" }
            }
        },
    }
}

#[cfg(not(target_arch = "wasm32"))]
use native::Bootstrap;
#[cfg(target_arch = "wasm32")]
use web::Bootstrap;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use dioxus::prelude::*;
    use wavesyncdb::WaveSyncDb;
    use wavesyncdb::dioxus::SyncHandle;

    use super::{ErrorSlot, render_error, render_pending};
    use crate::SyncConfig;
    use crate::{
        use_auto_lifecycle, use_wavesync_generation, use_wavesync_init, use_wavesync_opt,
        use_wavesync_provider_lazy,
    };

    #[doc(hidden)]
    #[component]
    pub fn Bootstrap(
        config: SyncConfig,
        user_id: String,
        psk: String,
        pending: Option<Element>,
        error: Option<ErrorSlot>,
        children: Element,
    ) -> Element {
        use_wavesync_provider_lazy();
        use_wavesync_generation();
        let init = use_wavesync_init();
        let db = use_wavesync_opt();
        let mut failure: Signal<Option<String>> = use_signal(|| None);

        // Mount-once: the props are fixed for this instance (the outer
        // `SyncProvider` keys it by user id).
        use_hook(move || {
            spawn(async move {
                let url = config.locator().user_db_url(&user_id);
                let result = init
                    .call_with(
                        &url,
                        config.topic(),
                        move |b| config.apply(b, &psk),
                        move |db| async move {
                            // Creates the tables and sync shadow tables for
                            // everything registered under the entity crate's
                            // name. Any other name silently creates nothing.
                            db.get_schema_registry(config.registry()).sync().await?;
                            if let Some(after_open) = config.after_open {
                                after_open(db).await?;
                            }
                            Ok(())
                        },
                    )
                    .await;
                if let Err(e) = result {
                    log::error!("sync bootstrap failed: {e}");
                    failure.set(Some(e.to_string()));
                }
            });
        });

        if let Some(msg) = failure() {
            return render_error(error, "Could not open the local database", msg);
        }
        match db() {
            Some(db) => rsx! {
                Ready { db, {children} }
            },
            None => render_pending(pending),
        }
    }

    /// Publishes the handle from a component that only ever renders once the
    /// database exists, so the hooks below run unconditionally.
    #[component]
    fn Ready(db: WaveSyncDb, children: Element) -> Element {
        // Resume syncing on foreground and reconnect after Wi-Fi ↔ cellular
        // switches. Android and iOS only (iOS needs the `ios-lifecycle`
        // feature); a no-op on desktop.
        use_auto_lifecycle(db.clone());
        // An unmount (logout, account switch) must stop this account's
        // engine, or it keeps gossiping with the old identity next to the new
        // one. Root-scope spawn: a task scoped to this component would be
        // cancelled with it before the shutdown is sent.
        let engine = db.clone();
        use_drop(move || {
            let engine = engine.clone();
            dioxus::dioxus_core::spawn_forever(async move { engine.shutdown().await });
        });
        use_context_provider(|| SyncHandle::new(db));
        rsx! {
            {children}
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use dioxus::prelude::*;
    use wavesyncdb::WebSyncClient;
    use wavesyncdb::dioxus::SyncHandle;

    use super::{ErrorSlot, render_error, render_pending};
    use crate::SyncConfig;
    use crate::status::WebClient;

    /// `?relay=<multiaddr>` in the page URL, for pointing a tab at a relay
    /// running locally without rebuilding.
    fn relay_override() -> Option<String> {
        let query = web_sys::window()
            .and_then(|w| w.location().search().ok())
            .unwrap_or_default();
        query
            .trim_start_matches('?')
            .split('&')
            .filter_map(|pair| pair.strip_prefix("relay="))
            .find(|v| !v.is_empty())
            .map(str::to_string)
    }

    #[doc(hidden)]
    #[component]
    pub fn Bootstrap(
        config: SyncConfig,
        user_id: String,
        psk: String,
        pending: Option<Element>,
        error: Option<ErrorSlot>,
        children: Element,
    ) -> Element {
        let _ = user_id; // keys this instance; the browser has no per-user file
        let mut client: Signal<Option<WebSyncClient>> = use_signal(|| None);
        let mut failure: Signal<Option<String>> = use_signal(|| None);
        // A hook: must run on every render, before any early return.
        let handle = SyncHandle::new(client);
        use_context_provider(|| WebClient(client));

        use_hook(move || {
            spawn(async move {
                let configured = config
                    .web_relay_addr()
                    .filter(|a| !a.is_empty())
                    .map(str::to_string);
                let Some(addr) = relay_override().or(configured) else {
                    failure.set(Some(
                        "no relay configured (SyncConfig::relay / web_relay)".into(),
                    ));
                    return;
                };
                match WebSyncClient::connect_via_relay(
                    &addr,
                    config.topic(),
                    Some(&psk),
                    config.web_store_name(),
                )
                .await
                {
                    Ok(c) => client.set(Some(c)),
                    Err(e) => {
                        log::error!("relay connection failed: {e:?}");
                        failure.set(Some(format!("{e:?}")));
                    }
                }
            });
        });

        if let Some(msg) = failure() {
            return render_error(error, "Could not reach the sync relay", msg);
        }
        if client.read().is_some() {
            rsx! {
                Ready { handle, {children} }
            }
        } else {
            render_pending(pending)
        }
    }

    #[component]
    fn Ready(handle: SyncHandle, children: Element) -> Element {
        use_context_provider(|| handle);
        rsx! {
            {children}
        }
    }
}
