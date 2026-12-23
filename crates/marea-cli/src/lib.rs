//! `marea new` — scaffolding for marea apps.
//!
//! Generates a workspace shaped `crates/{domain,data,ui,app-*}` from a set of
//! selected options. The layering it emits is the point: `domain` is pure
//! Rust, `data` owns every `#[cfg(target_arch)]` in the project, `ui` holds
//! one `Route` enum and one screen set for every target, and the `app-*`
//! crates are launchers. See `docs/scaffolding.md`.
//!
//! The crate is split so the parts that break silently are testable without
//! touching a filesystem:
//!
//! - [`options`] — what the wizard asks, what it derives, what it rejects.

/// Where generated projects fetch marea from when there is no local checkout.
pub const MAREA_GIT: &str = "https://github.com/pvg13/marea";

/// The release tag of this marea, `v` + the workspace version. Derived, not
/// written by hand, so bumping the version is the only step a release needs
/// for generated projects to point at it (the tag itself is pushed by
/// `RELEASING.md`'s steps).
pub const MAREA_TAG: &str = concat!("v", env!("CARGO_PKG_VERSION"));

pub mod options;

pub mod pins;

pub mod manifest;

pub mod locate;
pub mod lockfile;
pub mod prompts;
pub mod render;
pub mod verify;
pub mod write;
