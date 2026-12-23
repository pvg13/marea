//! {{ title }} persistence.
//!
//! This crate is the seam between a screen and a database. Natively the app
//! owns a SQLite file and gossips with its other devices peer-to-peer; in the
//! browser it holds no database at all and talks to a relay. marea-sync hides
//! that split (`SyncProvider`, `Table`), so this crate is written once and
//! holds no `#[cfg(target_arch)]` of its own beyond the entity derives.
//!
//! ```text
//! entities/     the synced tables (#[derive(SyncEntity)])
//! repo/         one typed repository per aggregate — what screens call
//! bootstrap.rs  the sync declaration (locator, topic, relay) + session glue
//! ```
//!
//! Screens never import `wavesyncdb`, never see a `SyncHandle`, and never
//! branch on the target. If a screen needs something this crate cannot do,
//! the fix is a method on a repository — not a `#[cfg]` in `ui`.

pub mod bootstrap;
pub mod entities;
pub mod repo;

/// A fresh, time-sortable unique id for a user-minted primary key (UUIDv7).
/// Synced rows need keys that are unique across devices without a server.
pub use marea_sync::new_id;

/// The schema-registry name WaveSyncDB keys this crate's entities under.
///
/// It must be expanded **here**, in the crate that defines the entities:
/// `registry_name!` is `CARGO_PKG_NAME`, and calling it from a launcher would
/// register zero tables and fail silently at runtime.
pub const REGISTRY: &str = marea_sync::registry_name!();
