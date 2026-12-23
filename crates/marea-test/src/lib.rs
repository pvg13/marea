//! Simulated multi-device meshes for testing marea apps.
//!
//! A [`Mesh`] is a group of devices that belong to one account: same sync
//! topic, same passphrase. Each [`Device`] is a **real** native WaveSyncDB
//! node with its own SQLite file and libp2p engine, running in the test
//! process. The devices find each other over loopback, so a test exercises
//! the same capture → gossip → apply → CRDT-merge path a phone and a laptop
//! go through, just on one machine and without a relay.
//!
//! ```rust,ignore
//! use marea_test::{Mesh, eventually};
//!
//! #[tokio::test(flavor = "multi_thread")]
//! async fn a_note_written_on_the_phone_reaches_the_laptop() {
//!     let mesh = Mesh::builder().registry(data::REGISTRY).build();
//!     let phone = mesh.device("phone").await;
//!     let laptop = mesh.device("laptop").await;
//!
//!     phone.save(&note("n1", "milk")).await.unwrap();
//!
//!     mesh.assert_converged::<note::Entity>().await;
//!     assert_eq!(laptop.get::<note::Entity>("n1").await.unwrap().body, "milk");
//! }
//! ```
//!
//! What a mesh simulates:
//!
//! - **Several devices**: [`Mesh::device`], [`Mesh::devices`].
//! - **Going offline and coming back**: [`Device::go_offline`] keeps the
//!   device's database (it can still write locally, just as a phone in a
//!   tunnel can) but cuts it off from every peer; [`Device::go_online`]
//!   rejoins and catches up.
//! - **App restarts**: [`Device::restart`] shuts the engine down and reopens
//!   the same file, as a relaunch does.
//! - **Other accounts**: [`Mesh::builder`] again with another passphrase. Two
//!   meshes never exchange data, which is how per-user isolation is tested.
//!
//! Writes go through marea-sync's facades ([`Device::save`],
//! [`Device::delete`]), the same ones apps must use. App code written against
//! `SyncHandle` runs unchanged against [`Device::handle`].
//!
//! **Screens.** [`Device::render`] mounts a component on a device with its
//! `SyncHandle` in context and renders it to HTML, so a test can write on one
//! device and watch another device's screen update ([`Screen::wait_for_text`]).
//!
//! Tests need a multi-threaded runtime: the engines run on it.
//! `#[tokio::test(flavor = "multi_thread")]`.

#![cfg(not(target_arch = "wasm32"))]

mod device;
mod mesh;
mod screen;
mod wait;

pub use device::Device;
pub use mesh::{Mesh, MeshBuilder, SchemaFn};
pub use screen::Screen;
pub use wait::{eventually, try_eventually};

/// Re-exported so tests can name the engine types without their own
/// wavesyncdb dependency (which would risk a second resolution).
pub use marea_sync::wavesyncdb;
