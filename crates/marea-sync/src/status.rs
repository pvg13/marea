//! [`use_sync_status`]: a small, cross-target "are we syncing?" summary for
//! status chips and offline banners.
//!
//! Natively it is derived from wavesyncdb's `NetworkStatus` (refreshed on
//! every network event). In the browser it follows the `WebSyncClient`'s
//! status channel when the client came from marea's
//! [`SyncProvider`](crate::SyncProvider); with a handle provided some other
//! way it reports [`SyncStatus::default`] (offline, no peers).
//!
//! For anything richer natively — NAT state, per-relay detail, browser
//! listen addresses — use `use_network_status(handle.db().clone())`.

use dioxus::prelude::*;

/// Where the relay link stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RelayState {
    /// No relay configured.
    #[default]
    Disabled,
    /// Dialling, or connected without a reservation yet.
    Connecting,
    /// Connected (natively: holding a circuit reservation, so other devices
    /// can reach this one through it).
    Connected,
}

/// A snapshot of sync connectivity.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncStatus {
    /// Some route to other devices exists: a connected peer or a live relay.
    /// `false` does not mean writes fail — they land locally and sync later.
    pub online: bool,
    /// Other devices of this group currently connected. Natively only peers
    /// that passed the membership check count; in the browser, every
    /// connected peer except the relay.
    pub peers: usize,
    pub relay: RelayState,
}

impl SyncStatus {
    fn derive(peers: usize, relay: RelayState) -> Self {
        Self {
            online: peers > 0 || relay == RelayState::Connected,
            peers,
            relay,
        }
    }
}

/// Live [`SyncStatus`] for the `SyncHandle` in context. Call below a
/// [`SyncProvider`](crate::SyncProvider).
#[cfg(not(target_arch = "wasm32"))]
pub fn use_sync_status() -> Memo<SyncStatus> {
    use wavesyncdb::RelayStatus;
    use wavesyncdb::dioxus::SyncHandle;

    let handle = use_context::<SyncHandle>();
    let net = crate::use_network_status(handle.db().clone());
    use_memo(move || {
        let s = net.read();
        let relay = match s.relay_status {
            RelayStatus::Disabled => RelayState::Disabled,
            RelayStatus::Connecting | RelayStatus::Connected => RelayState::Connecting,
            RelayStatus::Listening => RelayState::Connected,
        };
        // Group members only: the relay and not-yet-verified strangers on
        // the topic are connections, not devices of this account.
        let peers = s
            .connected_peers
            .iter()
            .filter(|p| p.is_group_member)
            .count();
        SyncStatus::derive(peers, relay)
    })
}

/// The client signal marea's web `SyncProvider` publishes, so status can be
/// read without widening `SyncHandle`.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
pub(crate) struct WebClient(pub Signal<Option<wavesyncdb::WebSyncClient>>);

/// Live [`SyncStatus`] for the web client in context. Call below a
/// [`SyncProvider`](crate::SyncProvider).
#[cfg(target_arch = "wasm32")]
pub fn use_sync_status() -> Memo<SyncStatus> {
    let client = try_use_context::<WebClient>().map(|c| c.0);
    let mut raw: Signal<Option<wavesyncdb::WebSyncStatus>> = use_signal(|| None);

    use_effect(move || {
        let Some(client) = client else { return };
        let Some(c) = client.read().clone() else {
            return;
        };
        let mut rx = c.subscribe_status();
        raw.set(Some(rx.borrow().clone()));
        spawn(async move {
            while rx.changed().await.is_ok() {
                let snapshot = rx.borrow().clone();
                raw.set(Some(snapshot));
            }
        });
    });

    use_memo(move || match raw.read().as_ref() {
        None => SyncStatus::default(),
        Some(s) => {
            let relay = match (s.relay_peer_id.is_some(), s.relay_connected) {
                (_, true) => RelayState::Connected,
                (true, false) => RelayState::Connecting,
                (false, false) => RelayState::Disabled,
            };
            let peers = s
                .connected_peer_ids
                .iter()
                .filter(|p| Some(*p) != s.relay_peer_id.as_ref())
                .count();
            SyncStatus::derive(peers, relay)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn online_needs_a_peer_or_a_live_relay() {
        assert!(!SyncStatus::derive(0, RelayState::Disabled).online);
        assert!(!SyncStatus::derive(0, RelayState::Connecting).online);
        assert!(SyncStatus::derive(0, RelayState::Connected).online);
        assert!(SyncStatus::derive(2, RelayState::Disabled).online);
        assert!(!SyncStatus::default().online);
    }
}
