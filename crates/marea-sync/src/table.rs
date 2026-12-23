//! [`Table<M>`]: live reads and safe writes for one synced table, on every
//! target, from one hook.
//!
//! ```rust,ignore
//! let items = marea_sync::use_table::<item::Model>();
//! let open = items.filter(|r| !r.done);        // live: re-renders on sync
//! spawn(async move { items.save(&row).await }); // full-row upsert
//! ```
//!
//! Reads come from wavesyncdb's `use_synced_table` (SeaORM natively,
//! IndexedDB in the browser) and are a `Signal`, so a change arriving from
//! another device re-renders whatever read it. Writes go through
//! [`SyncHandleExt`] — never the upstream `SyncHandle::submit`, which is
//! broken for user-minted primary keys natively.

use dioxus::prelude::*;
use wavesyncdb::SyncedTableEntity;
use wavesyncdb::dioxus::{SyncHandle, SyncSubmitError, use_synced_table};

use crate::SyncHandleExt;

/// What a primary-key value type must support for [`Table`] natively —
/// every `String` key does.
#[cfg(not(target_arch = "wasm32"))]
pub trait PkValue:
    Clone
    + Send
    + Sync
    + 'static
    + Into<sea_orm::Value>
    + From<String>
    + sea_orm::sea_query::FromValueTuple
{
}

#[cfg(not(target_arch = "wasm32"))]
impl<T> PkValue for T where
    T: Clone
        + Send
        + Sync
        + 'static
        + Into<sea_orm::Value>
        + From<String>
        + sea_orm::sea_query::FromValueTuple
{
}

/// A synced entity [`Table`] can serve. Implemented automatically for every
/// `#[derive(SyncEntity)]` model with a `String` primary key; app code never
/// names it except as a bound in its own generic helpers.
#[cfg(not(target_arch = "wasm32"))]
pub trait TableRow:
    SyncedTableEntity<
    Entity: sea_orm::EntityTrait<PrimaryKey: sea_orm::PrimaryKeyTrait<ValueType: PkValue>>,
>
{
}

#[cfg(not(target_arch = "wasm32"))]
impl<M> TableRow for M where
    M: SyncedTableEntity<
        Entity: sea_orm::EntityTrait<PrimaryKey: sea_orm::PrimaryKeyTrait<ValueType: PkValue>>,
    >
{
}

/// A synced entity [`Table`] can serve (every `#[derive(SyncEntity)]` model).
#[cfg(target_arch = "wasm32")]
pub trait TableRow: SyncedTableEntity {}

#[cfg(target_arch = "wasm32")]
impl<M: SyncedTableEntity> TableRow for M {}

/// The row's primary key, stringified the way the sync engine does.
fn pk_of<M: TableRow>(row: &M) -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        wavesyncdb::SyncedModel::wavesync_pk_string(row)
    }
    #[cfg(target_arch = "wasm32")]
    {
        wavesyncdb::BrowserEntity::pk(row)
    }
}

/// Live access to one synced table. Cheap to clone; capture clones in event
/// handlers.
pub struct Table<M: 'static> {
    handle: SyncHandle,
    rows: Signal<Vec<M>>,
}

impl<M: 'static> Clone for Table<M> {
    // `SyncHandle` is `Copy` only on wasm.
    #[allow(clippy::clone_on_copy)]
    fn clone(&self) -> Self {
        Self {
            handle: self.handle.clone(),
            rows: self.rows,
        }
    }
}

impl<M: 'static> PartialEq for Table<M> {
    /// Same table signal ⇒ same table (so a `Table` can be a prop).
    fn eq(&self, other: &Self) -> bool {
        self.rows == other.rows
    }
}

/// The [`Table`] for `M`, reading the `SyncHandle` that
/// [`SyncProvider`](crate::SyncProvider) put in context. A hook: call it
/// unconditionally at the top of a component below the provider. Panics if
/// there is no `SyncHandle` in context.
pub fn use_table<M: TableRow>() -> Table<M> {
    let handle = use_context::<SyncHandle>();
    Table::new(handle)
}

impl<M: TableRow> Table<M> {
    /// A table over an explicit handle (e.g. a second group). A hook, same
    /// rules as [`use_table`].
    #[allow(clippy::clone_on_copy)] // `SyncHandle` is `Copy` only on wasm
    pub fn new(handle: SyncHandle) -> Self {
        let rows = use_synced_table::<M>(handle.clone());
        Self { handle, rows }
    }

    /// The live rows signal itself, for memos and effects.
    pub fn rows(&self) -> Signal<Vec<M>> {
        self.rows
    }

    /// Every row, in engine order. Subscribes the caller.
    pub fn all(&self) -> Vec<M> {
        self.rows.read().clone()
    }

    /// The row whose primary key is `pk`. Subscribes the caller.
    pub fn get(&self, pk: &str) -> Option<M> {
        self.rows.read().iter().find(|r| pk_of(*r) == pk).cloned()
    }

    /// Rows matching `pred`. Subscribes the caller.
    pub fn filter(&self, pred: impl Fn(&M) -> bool) -> Vec<M> {
        self.rows
            .read()
            .iter()
            .filter(|r| pred(r))
            .cloned()
            .collect()
    }

    /// Number of rows. Subscribes the caller.
    pub fn len(&self) -> usize {
        self.rows.read().len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.read().is_empty()
    }

    /// Insert or update `row` by primary key, every column tracked.
    pub async fn save(&self, row: &M) -> Result<(), SyncSubmitError> {
        self.handle.submit_upsert(row).await
    }

    /// Delete the row whose primary key is `pk` (a synced tombstone).
    pub async fn delete(&self, pk: &str) -> Result<(), SyncSubmitError> {
        self.handle.delete_row::<M>(pk).await
    }

    /// The underlying handle, for anything this API does not cover.
    pub fn handle(&self) -> &SyncHandle {
        &self.handle
    }
}
