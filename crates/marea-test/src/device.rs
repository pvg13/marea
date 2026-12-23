use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use marea_sync::SyncDbExt;
use marea_sync::wavesyncdb::dioxus::SyncHandle;
use sea_orm::{
    ColumnTrait, DbErr, EntityTrait, Iterable, PrimaryKeyToColumn, QueryFilter, QueryOrder,
};
use wavesyncdb::{NodeId, SyncedTableEntity, WaveSyncDb, WaveSyncDbBuilder};

use crate::mesh::{MeshInner, Schema};

pub(crate) struct DeviceInner {
    pub(crate) name: String,
    mesh: Arc<MeshInner>,
    url: String,
    node_id: NodeId,
    db: RwLock<Option<WaveSyncDb>>,
    /// On the mesh's topic (as opposed to isolated, or stopped).
    online: AtomicBool,
}

impl DeviceInner {
    pub(crate) fn is_online(&self) -> bool {
        self.online.load(Ordering::SeqCst)
    }

    fn db(&self) -> WaveSyncDb {
        self.db
            .read()
            .unwrap()
            .clone()
            .unwrap_or_else(|| panic!("device {:?} has been shut down", self.name))
    }

    /// Addresses other devices can dial this one on: loopback ones when the
    /// node advertises any (always, on a normal machine), else everything.
    pub(crate) fn dial_addrs(&self) -> Vec<String> {
        let Some(db) = self.db.read().unwrap().clone() else {
            return Vec::new();
        };
        let all = db.network_status().listen_addrs;
        let local: Vec<String> = all
            .iter()
            .filter(|a| a.starts_with("/ip4/127.0.0.1/"))
            .cloned()
            .collect();
        if local.is_empty() { all } else { local }
    }
}

/// One simulated device: a real WaveSyncDB node with its own database file.
///
/// Cheap to clone; clones are the same device.
#[derive(Clone)]
pub struct Device {
    pub(crate) inner: Arc<DeviceInner>,
}

impl Device {
    pub(crate) async fn start(mesh: Arc<MeshInner>, name: &str) -> Device {
        let file: String = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let path = mesh.dir.join(format!("{file}.db"));
        let url = format!("sqlite:{}?mode=rwc", path.display());
        let node_id = NodeId(*uuid::Uuid::new_v4().as_bytes());
        let inner = Arc::new(DeviceInner {
            name: name.to_string(),
            mesh,
            url,
            node_id,
            db: RwLock::new(None),
            online: AtomicBool::new(false),
        });
        let device = Device { inner };
        device.open(true).await;
        device
    }

    /// Build the engine on this device's file. `on_mesh`: join the mesh's
    /// topic and dial the other devices; otherwise run alone on a private
    /// topic no one else is on.
    async fn open(&self, on_mesh: bool) {
        let mesh = &self.inner.mesh;
        let topic = if on_mesh {
            mesh.topic.clone()
        } else {
            format!("{}-isolated-{}", mesh.topic, uuid::Uuid::new_v4().simple())
        };

        let mut b = WaveSyncDbBuilder::new(&self.inner.url, &topic)
            .with_node_id(self.inner.node_id)
            .with_passphrase(&mesh.passphrase)
            .with_sync_interval(mesh.sync_interval)
            .with_mdns_enabled(mesh.mdns && on_mesh);
        if mesh.mdns {
            b = b
                .with_mdns_query_interval(Duration::from_millis(100))
                .with_mdns_ttl(Duration::from_secs(5));
        }
        if on_mesh {
            for addr in mesh.bootstrap_addrs(&self.inner.name) {
                b = b.with_bootstrap_peer(&addr);
            }
        }
        if let Some(customize) = &mesh.customize {
            b = customize(b);
        }

        let db = b.build().await.unwrap_or_else(|e| {
            panic!("device {:?}: engine failed to start: {e}", self.inner.name)
        });
        let schema = match &mesh.schema {
            Schema::Registry(prefix) => db.get_schema_registry(prefix),
            Schema::Custom(f) => f(db.schema()),
        };
        schema
            .sync()
            .await
            .unwrap_or_else(|e| panic!("device {:?}: schema sync failed: {e}", self.inner.name));

        // Others dial us by these; they appear with the engine's first status
        // update, which can land after `build()` returns.
        let ready = crate::wait::try_eventually(Duration::from_secs(10), || {
            let db = db.clone();
            async move {
                let st = db.network_status();
                !st.local_peer_id.0.is_empty() && !st.listen_addrs.is_empty()
            }
        })
        .await;
        if !ready {
            log::warn!("device {:?}: no listen address after 10s", self.inner.name);
        }

        *self.inner.db.write().unwrap() = Some(db);
        self.inner.online.store(on_mesh, Ordering::SeqCst);
    }

    async fn close(&self) {
        let db = self.inner.db.write().unwrap().take();
        self.inner.online.store(false, Ordering::SeqCst);
        if let Some(db) = db {
            db.shutdown().await;
        }
    }

    pub(crate) fn mesh_timeout(&self) -> Duration {
        self.inner.mesh.timeout
    }

    pub fn name(&self) -> &str {
        &self.inner.name
    }

    /// The device's engine, for anything this API does not cover. After a
    /// [`restart`](Self::restart) or [`go_offline`](Self::go_offline) it is a
    /// new engine: fetch it again rather than keeping an old one.
    pub fn db(&self) -> WaveSyncDb {
        self.inner.db()
    }

    /// A `SyncHandle` over this device, so repository code written for the
    /// app (`SyncHandleExt::submit_upsert`, …) runs against it unchanged.
    pub fn handle(&self) -> SyncHandle {
        SyncHandle::new(self.db())
    }

    /// The device's database file, as a SQLite URL.
    pub fn db_url(&self) -> &str {
        &self.inner.url
    }

    /// Whether the device is on the mesh (not offline or shut down).
    pub fn is_online(&self) -> bool {
        self.inner.is_online()
    }

    /// The libp2p peer id this device presents.
    pub fn peer_id(&self) -> String {
        self.db().network_status().local_peer_id.0
    }

    /// Peers verified as members of this device's group right now.
    pub fn group_peers(&self) -> usize {
        match self.inner.db.read().unwrap().as_ref() {
            Some(db) => db
                .network_status()
                .connected_peers
                .iter()
                .filter(|p| p.is_group_member)
                .count(),
            None => 0,
        }
    }

    /// Insert or update a row through marea-sync's full-row upsert facade.
    pub async fn save<M: SyncedTableEntity>(&self, row: &M) -> Result<(), DbErr> {
        self.db().submit_upsert(row).await
    }

    /// Delete a row by primary key through marea-sync's facade.
    pub async fn delete<M: SyncedTableEntity>(&self, pk: &str) -> Result<(), DbErr> {
        self.db().delete_row::<M>(pk).await
    }

    /// Every row of `E` on this device, ordered by primary key, so two
    /// devices' results compare equal exactly when they hold the same data.
    pub async fn rows<E: EntityTrait>(&self) -> Vec<E::Model>
    where
        E::Model: Send + Sync,
    {
        let mut q = E::find();
        for pk in <E::PrimaryKey as Iterable>::iter() {
            q = q.order_by_asc(pk.into_column());
        }
        q.all(&self.db()).await.unwrap_or_else(|e| {
            panic!(
                "device {:?}: reading {}: {e}",
                self.inner.name,
                E::default().table_name()
            )
        })
    }

    /// One row of `E` by (single-column) primary key.
    pub async fn get<E: EntityTrait>(&self, pk: &str) -> Option<E::Model>
    where
        E::Model: Send + Sync,
    {
        let col = <E::PrimaryKey as Iterable>::iter().next()?.into_column();
        E::find()
            .filter(col.eq(pk))
            .one(&self.db())
            .await
            .unwrap_or_else(|e| panic!("device {:?}: reading row {pk}: {e}", self.inner.name))
    }

    /// Wait until this device holds row `pk` of `E` and `check` accepts it.
    pub async fn wait_for<E, F>(&self, pk: &str, check: F) -> E::Model
    where
        E: EntityTrait,
        E::Model: Send + Sync,
        F: Fn(&E::Model) -> bool,
    {
        let timeout = self.inner.mesh.timeout;
        let ok = crate::wait::try_eventually(timeout, || async {
            self.get::<E>(pk).await.is_some_and(|m| check(&m))
        })
        .await;
        let last = self.get::<E>(pk).await;
        match (ok, last) {
            (true, Some(m)) => m,
            (_, last) => panic!(
                "device {:?}: row {pk} of {} never matched within {timeout:?}; last seen: {last:?}",
                self.inner.name,
                E::default().table_name()
            ),
        }
    }

    /// Wait until row `pk` of `E` is gone from this device.
    pub async fn wait_gone<E: EntityTrait>(&self, pk: &str)
    where
        E::Model: Send + Sync,
    {
        let timeout = self.inner.mesh.timeout;
        let gone =
            crate::wait::try_eventually(timeout, || async { self.get::<E>(pk).await.is_none() })
                .await;
        assert!(
            gone,
            "device {:?}: row {pk} of {} still present after {timeout:?}",
            self.inner.name,
            E::default().table_name()
        );
    }

    /// Cut the device off from every peer while keeping its database usable,
    /// as a phone in airplane mode: local writes still work (and are
    /// captured for sync), nothing goes in or out.
    pub async fn go_offline(&self) {
        self.close().await;
        self.open(false).await;
    }

    /// Rejoin the mesh: dial the online devices and catch up both ways.
    pub async fn go_online(&self) {
        self.close().await;
        self.open(true).await;
    }

    /// Shut the engine down and reopen the same file, as an app relaunch.
    /// The device comes back on the mesh.
    pub async fn restart(&self) {
        self.go_online().await;
    }

    /// Stop the engine for good (`Mesh::shutdown`).
    pub(crate) async fn go_offline_for_good(&self) {
        self.close().await;
    }
}
