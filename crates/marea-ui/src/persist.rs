//! [`use_persisted`] — a signal that survives restarts, for app settings.
//!
//! Backed by `dioxus-sdk-storage`'s `LocalStorage` — the same store
//! [`provide_locale`](crate::provide_locale) uses: `localStorage` on the web,
//! a file in the app's data directory on native (set it once at startup with
//! `dioxus_sdk_storage::set_dir!`, as the showcase does). Changes made in
//! one window or tab reach the others.
//!
//! ```rust,ignore
//! #[derive(Serialize, Deserialize, Clone, PartialEq, Default)]
//! struct Prefs { compact: bool, week_starts_monday: bool }
//!
//! let mut prefs = use_persisted("myapp.prefs", Prefs::default);
//! Switch { checked: prefs().compact, onchange: move |v| prefs.write().compact = v }
//! ```
//!
//! Keys are app-chosen; prefix them with the app's name so two apps served
//! from the same origin don't collide. Changing a key (or the stored type in
//! a non-backward-compatible way) loses the stored value — an undecodable
//! entry falls back to `init`.

use dioxus::prelude::*;
use dioxus_sdk_storage::{LocalStorage, use_synced_storage};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// A [`Signal`] persisted under `key`: starts from the stored value (or
/// `init()` when there is none or it can't be decoded), and every write is
/// saved. A hook — call it unconditionally at the component top.
pub fn use_persisted<T>(key: impl Into<String>, init: impl FnOnce() -> T) -> Signal<T>
where
    T: Serialize + DeserializeOwned + Clone + PartialEq + Send + Sync + 'static,
{
    use_synced_storage::<LocalStorage, T>(key.into(), init)
}
