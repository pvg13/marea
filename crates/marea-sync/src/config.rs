//! [`SyncConfig`]: everything an app has to *declare* about its sync setup.
//!
//! One `const` per app, the same value on every target. The native
//! [`SyncProvider`](crate::SyncProvider) reads the database location, relay
//! and node roles from it; the web one reads the relay and IndexedDB store
//! name. Fields a target has no use for are simply ignored there, so the app
//! never needs a `#[cfg]` to describe itself.
//!
//! ```rust,ignore
//! pub const SYNC: SyncConfig = SyncConfig::new(
//!     DbLocator::new("MyApp", "my_app.db"),
//!     "my-app",                    // gossip topic — permanent
//!     crate::REGISTRY,             // registry_name!() of the entity crate
//! )
//! .relay("/dns4/relay.example/tcp/443/wss/p2p/12D3Koo…")
//! .web_store("my-app-web");      // IndexedDB name — permanent
//! ```
//!
//! # Compatibility invariants
//!
//! `locator`, `topic` and `web_store` are on-disk / on-wire contracts once an
//! app ships: changing the locator orphans every install's database,
//! changing the topic splits the mesh, changing the store name gives every
//! browser a fresh peer identity and an empty local cache.

use crate::DbLocator;

/// Customises the native `WaveSyncDbBuilder` after marea applied the
/// config: anything [`SyncConfig`] has no flag for (sync interval, tombstone
/// retention, extra relays, listen ports…).
#[cfg(not(target_arch = "wasm32"))]
pub type ConfigureBuilder = fn(wavesyncdb::WaveSyncDbBuilder) -> wavesyncdb::WaveSyncDbBuilder;

/// The future an [`AfterOpen`] hook returns.
#[cfg(not(target_arch = "wasm32"))]
pub type AfterOpenFuture =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), sea_orm::DbErr>>>>;

/// Runs once the native database is open and the registry's tables exist,
/// before anything below the provider renders — the place for
/// [`schema::ensure_columns`](crate::schema::ensure_columns) on existing
/// installs.
///
/// ```rust,ignore
/// fn reconcile(db: WaveSyncDb) -> AfterOpenFuture {
///     Box::pin(async move {
///         marea_sync::schema::ensure_columns(&db, "item", &[("note", "TEXT")]).await
///     })
/// }
/// ```
#[cfg(not(target_arch = "wasm32"))]
pub type AfterOpen = fn(wavesyncdb::WaveSyncDb) -> AfterOpenFuture;

/// An app's sync declaration. Build it in a `const` with [`SyncConfig::new`]
/// and the chained `const fn` setters; read it through the accessors.
#[derive(Clone, Copy, Debug)]
pub struct SyncConfig {
    pub(crate) locator: DbLocator,
    pub(crate) topic: &'static str,
    pub(crate) registry: &'static str,
    pub(crate) relay: Option<&'static str>,
    pub(crate) web_relay: Option<&'static str>,
    pub(crate) web_store: Option<&'static str>,
    pub(crate) member_relay: bool,
    pub(crate) mailbox_host: bool,
    pub(crate) browser_listener_port: Option<u16>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) configure: Option<ConfigureBuilder>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) after_open: Option<AfterOpen>,
}

impl SyncConfig {
    /// The three things every app has: where its database lives, the topic
    /// its devices meet on, and the registry its entities are keyed under
    /// (always `registry_name!()` expanded **in the entity crate**).
    pub const fn new(locator: DbLocator, topic: &'static str, registry: &'static str) -> Self {
        Self {
            locator,
            topic,
            registry,
            relay: None,
            web_relay: None,
            web_store: None,
            member_relay: false,
            mailbox_host: false,
            browser_listener_port: None,
            #[cfg(not(target_arch = "wasm32"))]
            configure: None,
            #[cfg(not(target_arch = "wasm32"))]
            after_open: None,
        }
    }

    /// Relay for WAN reachability and discovery. Natively it is used as both
    /// the circuit relay and the rendezvous server (one relay serves both
    /// roles); the browser dials it too unless [`Self::web_relay`] is set.
    pub const fn relay(mut self, multiaddr: &'static str) -> Self {
        self.relay = Some(multiaddr);
        self
    }

    /// A different relay address for the browser — browsers can only dial
    /// `/wss` (or `/ws` from an `http://` page), so use this when the native
    /// relay address is QUIC or TCP. A `?relay=<multiaddr>` query parameter
    /// on the page URL still overrides both at runtime.
    pub const fn web_relay(mut self, multiaddr: &'static str) -> Self {
        self.web_relay = Some(multiaddr);
        self
    }

    /// IndexedDB store name for the web build. It scopes the browser's
    /// persistent peer identity and shadow tables. Defaults to the topic.
    pub const fn web_store(mut self, name: &'static str) -> Self {
        self.web_store = Some(name);
        self
    }

    /// Serve relay circuits for this node's own groups
    /// (`WaveSyncDbBuilder::with_member_relay`), so members keep reaching
    /// each other while the public relay is down. For always-on hosts with a
    /// reachable address; **not for phones** (battery and data).
    pub const fn member_relay(mut self, enabled: bool) -> Self {
        self.member_relay = enabled;
        self
    }

    /// Host the sealed mailbox for this node's own groups
    /// (`WaveSyncDbBuilder::with_mailbox_host`), so a write made while every
    /// other device is offline survives without the relay. For always-on
    /// desktops and servers; **never on phones**.
    pub const fn mailbox_host(mut self, enabled: bool) -> Self {
        self.mailbox_host = enabled;
        self
    }

    /// Accept direct WebRTC connections from browser tabs on this UDP port
    /// (`WaveSyncDbBuilder::with_browser_listener`). Takes effect only when
    /// marea-sync's `browser-listener` feature is on — otherwise it is logged
    /// and ignored. Use a fixed port and open it in the firewall: browsers
    /// cache the address.
    pub const fn browser_listener(mut self, port: u16) -> Self {
        self.browser_listener_port = Some(port);
        self
    }

    /// Final say over the native builder, applied after everything above.
    #[cfg(not(target_arch = "wasm32"))]
    pub const fn configure(mut self, f: ConfigureBuilder) -> Self {
        self.configure = Some(f);
        self
    }

    /// Run `f` once the native database is open and its tables exist.
    #[cfg(not(target_arch = "wasm32"))]
    pub const fn after_open(mut self, f: AfterOpen) -> Self {
        self.after_open = Some(f);
        self
    }

    pub const fn locator(&self) -> DbLocator {
        self.locator
    }

    pub const fn topic(&self) -> &'static str {
        self.topic
    }

    pub const fn registry(&self) -> &'static str {
        self.registry
    }

    /// The native relay, if any.
    pub const fn relay_addr(&self) -> Option<&'static str> {
        self.relay
    }

    /// The relay the browser dials before any `?relay=` override:
    /// [`Self::web_relay`] if set, else [`Self::relay`].
    pub const fn web_relay_addr(&self) -> Option<&'static str> {
        match self.web_relay {
            Some(r) => Some(r),
            None => self.relay,
        }
    }

    /// The IndexedDB store name: [`Self::web_store`] if set, else the topic.
    pub const fn web_store_name(&self) -> &'static str {
        match self.web_store {
            Some(s) => s,
            None => self.topic,
        }
    }

    /// Apply this config to a native builder: passphrase, relay +
    /// rendezvous, node roles, the iOS mDNS opt-out, then the app's own
    /// [`Self::configure`] hook last.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn apply(
        &self,
        builder: wavesyncdb::WaveSyncDbBuilder,
        passphrase: &str,
    ) -> wavesyncdb::WaveSyncDbBuilder {
        let mut b = builder.with_passphrase(passphrase);
        // An empty string is "no relay" (e.g. an unset build-time override).
        if let Some(relay) = self.relay.filter(|r| !r.is_empty()) {
            // Peers that cannot see each other over mDNS reserve a circuit
            // through the relay and find each other by registering in the
            // same rendezvous namespace. One relay serves both roles.
            b = b.with_relay_server(relay).with_rendezvous_server(relay);
        }
        if self.member_relay {
            b = b.with_member_relay(true);
        }
        if self.mailbox_host {
            b = b.with_mailbox_host(true);
        }
        if let Some(port) = self.browser_listener_port {
            #[cfg(feature = "browser-listener")]
            {
                b = b.with_browser_listener(port);
            }
            #[cfg(not(feature = "browser-listener"))]
            log::warn!(
                "SyncConfig::browser_listener({port}) ignored: enable marea-sync's \
                 `browser-listener` feature"
            );
        }
        // iOS cannot multicast without the
        // `com.apple.developer.networking.multicast` entitlement, so mDNS
        // there only logs "No route to host" and never finds a peer.
        #[cfg(target_os = "ios")]
        {
            b = b.with_mdns_enabled(false);
        }
        if let Some(f) = self.configure {
            b = f(b);
        }
        b
    }
}

/// Function pointers compare by address (cast first: comparing `fn` values
/// directly is lint-flagged as unpredictable). Only used so the config can be
/// a Dioxus prop.
impl PartialEq for SyncConfig {
    fn eq(&self, other: &Self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        let hooks_eq = self.configure.map(|f| f as usize) == other.configure.map(|f| f as usize)
            && self.after_open.map(|f| f as usize) == other.after_open.map(|f| f as usize);
        #[cfg(target_arch = "wasm32")]
        let hooks_eq = true;
        hooks_eq
            && self.locator == other.locator
            && self.topic == other.topic
            && self.registry == other.registry
            && self.relay == other.relay
            && self.web_relay == other.web_relay
            && self.web_store == other.web_store
            && self.member_relay == other.member_relay
            && self.mailbox_host == other.mailbox_host
            && self.browser_listener_port == other.browser_listener_port
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: SyncConfig = SyncConfig::new(DbLocator::new("App", "app.db"), "app", "data");

    #[test]
    fn defaults_fall_back_sensibly() {
        assert_eq!(BASE.relay_addr(), None);
        assert_eq!(BASE.web_relay_addr(), None);
        assert_eq!(BASE.web_store_name(), "app");
        let base = BASE;
        assert!(!base.member_relay && !base.mailbox_host);
    }

    #[test]
    fn the_browser_dials_the_native_relay_unless_told_otherwise() {
        const ONE: SyncConfig = BASE.relay("/dns4/r/tcp/443/wss/p2p/x");
        assert_eq!(ONE.web_relay_addr(), Some("/dns4/r/tcp/443/wss/p2p/x"));
        const TWO: SyncConfig = ONE.web_relay("/dns4/w/tcp/443/wss/p2p/y");
        assert_eq!(TWO.relay_addr(), Some("/dns4/r/tcp/443/wss/p2p/x"));
        assert_eq!(TWO.web_relay_addr(), Some("/dns4/w/tcp/443/wss/p2p/y"));
    }

    #[test]
    fn the_permanent_strings_pass_through_untouched() {
        const C: SyncConfig = BASE.web_store("app-web");
        assert_eq!(C.locator(), DbLocator::new("App", "app.db"));
        assert_eq!(C.topic(), "app");
        assert_eq!(C.registry(), "data");
        assert_eq!(C.web_store_name(), "app-web");
    }

    #[test]
    fn equality_sees_every_field() {
        assert_eq!(BASE, BASE);
        assert_ne!(BASE, BASE.member_relay(true));
        assert_ne!(BASE, BASE.mailbox_host(true));
        assert_ne!(BASE, BASE.browser_listener(9000));
        fn id(b: wavesyncdb::WaveSyncDbBuilder) -> wavesyncdb::WaveSyncDbBuilder {
            b
        }
        assert_ne!(BASE, BASE.configure(id));
        assert_eq!(BASE.configure(id), BASE.configure(id));
    }
}
