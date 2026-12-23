//! Synced tables.
//!
//! Every entity here is registered with WaveSyncDB under [`crate::REGISTRY`]
//! and replicated to the account's other devices. Adding one means adding the
//! module here: `#[derive(SyncEntity)]` registers it, and `SyncProvider`
//! creates its table on the next launch.
{% if with_example %}
pub mod item;
{%- else %}
// Your entities go here.
{%- endif %}
