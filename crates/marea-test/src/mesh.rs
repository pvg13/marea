use std::fmt::Debug;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sea_orm::EntityTrait;
use wavesyncdb::{SchemaBuilder, WaveSyncDbBuilder};

use crate::device::{Device, DeviceInner};
use crate::wait::try_eventually;

/// Which entities a device's database creates and syncs.
///
/// Higher-ranked because [`SchemaBuilder`] borrows the database it registers
/// into. Most tests want [`MeshBuilder::registry`] instead.
pub type SchemaFn = Arc<dyn for<'a> Fn(SchemaBuilder<'a>) -> SchemaBuilder<'a> + Send + Sync>;

type BuilderFn = Arc<dyn Fn(WaveSyncDbBuilder) -> WaveSyncDbBuilder + Send + Sync>;

/// Configures a [`Mesh`]. Start from [`Mesh::builder`].
pub struct MeshBuilder {
    topic: Option<String>,
    passphrase: Option<String>,
    schema: Option<Schema>,
    sync_interval: Duration,
    timeout: Duration,
    mdns: bool,
    customize: Option<BuilderFn>,
}

#[derive(Clone)]
pub(crate) enum Schema {
    /// `db.get_schema_registry(prefix)`: everything the derive registered
    /// under that module-path prefix.
    Registry(&'static str),
    /// `db.schema()` handed to the caller's closure.
    Custom(SchemaFn),
}

impl MeshBuilder {
    /// Sync every entity registered under `prefix`: the value of the app's
    /// `marea_sync::registry_name!()` constant (`data::REGISTRY`), or in a
    /// test file, the module path its entities live under.
    pub fn registry(mut self, prefix: &'static str) -> Self {
        self.schema = Some(Schema::Registry(prefix));
        self
    }

    /// Register entities by hand: `.schema(|s| s.register(note::Entity))`.
    pub fn schema<F>(mut self, f: F) -> Self
    where
        F: for<'a> Fn(SchemaBuilder<'a>) -> SchemaBuilder<'a> + Send + Sync + 'static,
    {
        self.schema = Some(Schema::Custom(Arc::new(f)));
        self
    }

    /// The account's passphrase (in an app, the session PSK). Defaults to a
    /// fresh random one per mesh, so meshes are isolated from each other the
    /// way two accounts are.
    pub fn passphrase(mut self, passphrase: impl Into<String>) -> Self {
        self.passphrase = Some(passphrase.into());
        self
    }

    /// The gossip topic. Defaults to a unique one per mesh so tests running in
    /// parallel never see each other. Set it, with different passphrases, to
    /// test that two accounts sharing an app topic stay apart.
    pub fn topic(mut self, topic: impl Into<String>) -> Self {
        self.topic = Some(topic.into());
        self
    }

    /// How often each engine runs its periodic catch-up. Default 1 s: much
    /// faster than an app's, so missed gossip is repaired within a test's
    /// patience.
    pub fn sync_interval(mut self, interval: Duration) -> Self {
        self.sync_interval = interval;
        self
    }

    /// How long the mesh's own waits ([`Mesh::assert_converged`],
    /// [`Mesh::wait_connected`]) give the devices. Default 30 s.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Also discover peers over mDNS. Off by default: devices dial each
    /// other's loopback addresses directly, which does not depend on the
    /// machine (or CI runner) allowing multicast.
    pub fn mdns(mut self, enabled: bool) -> Self {
        self.mdns = enabled;
        self
    }

    /// Any further engine configuration, applied last to every device the
    /// mesh builds (including on restart). For example
    /// `.customize(|b| b.with_member_relay(true))`.
    pub fn customize<F>(mut self, f: F) -> Self
    where
        F: Fn(WaveSyncDbBuilder) -> WaveSyncDbBuilder + Send + Sync + 'static,
    {
        self.customize = Some(Arc::new(f));
        self
    }

    /// Finish. Panics if no schema was given: a mesh that syncs nothing
    /// would make every test pass vacuously.
    pub fn build(self) -> Mesh {
        let schema = self
            .schema
            .expect("Mesh needs a schema: call .registry(REGISTRY) or .schema(|s| s.register(…))");
        let id = uuid::Uuid::new_v4().simple().to_string();
        let dir = std::env::temp_dir().join(format!("marea-test-{id}"));
        std::fs::create_dir_all(&dir).expect("create the mesh's temp directory");
        Mesh {
            inner: Arc::new(MeshInner {
                topic: self.topic.unwrap_or_else(|| format!("marea-test-{id}")),
                passphrase: self
                    .passphrase
                    .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
                schema,
                sync_interval: self.sync_interval,
                timeout: self.timeout,
                mdns: self.mdns,
                customize: self.customize,
                dir,
                devices: Mutex::new(Vec::new()),
            }),
        }
    }
}

pub(crate) struct MeshInner {
    pub(crate) topic: String,
    pub(crate) passphrase: String,
    pub(crate) schema: Schema,
    pub(crate) sync_interval: Duration,
    pub(crate) timeout: Duration,
    pub(crate) mdns: bool,
    pub(crate) customize: Option<BuilderFn>,
    pub(crate) dir: PathBuf,
    pub(crate) devices: Mutex<Vec<Arc<DeviceInner>>>,
}

impl MeshInner {
    /// Loopback addresses of every online device except `except`, to dial on
    /// startup.
    pub(crate) fn bootstrap_addrs(&self, except: &str) -> Vec<String> {
        let devices = self.devices.lock().unwrap().clone();
        devices
            .iter()
            .filter(|d| d.name != except && d.is_online())
            .flat_map(|d| d.dial_addrs())
            .collect()
    }
}

impl Drop for MeshInner {
    fn drop(&mut self) {
        // Engines may still hold the files open on some platforms; best effort.
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

/// A group of simulated devices sharing one account. See the crate docs.
#[derive(Clone)]
pub struct Mesh {
    inner: Arc<MeshInner>,
}

impl Mesh {
    pub fn builder() -> MeshBuilder {
        MeshBuilder {
            topic: None,
            passphrase: None,
            schema: None,
            sync_interval: Duration::from_secs(1),
            timeout: Duration::from_secs(30),
            mdns: false,
            customize: None,
        }
    }

    /// Bring up a device: a fresh database, the schema created, the engine
    /// running and dialing every device already online.
    ///
    /// Panics on a duplicate name or if the engine cannot start: in a test
    /// there is nothing sensible to do but stop.
    pub async fn device(&self, name: &str) -> Device {
        {
            let devices = self.inner.devices.lock().unwrap();
            assert!(
                devices.iter().all(|d| d.name != name),
                "a device named {name:?} already exists in this mesh"
            );
        }
        let device = Device::start(self.inner.clone(), name).await;
        self.inner
            .devices
            .lock()
            .unwrap()
            .push(device.inner.clone());
        device
    }

    /// `n` devices named `device-0` … `device-{n-1}`.
    pub async fn devices(&self, n: usize) -> Vec<Device> {
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(self.device(&format!("device-{i}")).await);
        }
        out
    }

    /// Every device this mesh has started, online or not.
    pub fn all(&self) -> Vec<Device> {
        self.inner
            .devices
            .lock()
            .unwrap()
            .iter()
            .cloned()
            .map(|inner| Device { inner })
            .collect()
    }

    fn online(&self) -> Vec<Device> {
        self.all().into_iter().filter(|d| d.is_online()).collect()
    }

    /// The account passphrase every device of this mesh uses.
    pub fn passphrase(&self) -> &str {
        &self.inner.passphrase
    }

    /// The gossip topic every device of this mesh uses.
    pub fn topic(&self) -> &str {
        &self.inner.topic
    }

    pub fn timeout(&self) -> Duration {
        self.inner.timeout
    }

    /// Wait until every online device has verified every other online device
    /// as a member of the group.
    pub async fn wait_connected(&self) {
        let online = self.online();
        let want = online.len().saturating_sub(1);
        let ok = try_eventually(self.inner.timeout, || {
            let online = online.clone();
            async move { online.iter().all(|d| d.group_peers() >= want) }
        })
        .await;
        if !ok {
            let report: Vec<String> = online
                .iter()
                .map(|d| format!("{}: {} of {want} peers", d.name(), d.group_peers()))
                .collect();
            panic!(
                "devices did not all connect within {:?}: {}",
                self.inner.timeout,
                report.join(", ")
            );
        }
    }

    /// Wait until every online device holds exactly the same rows of `E`,
    /// and return them. Panics with each device's rows if they never agree.
    pub async fn assert_converged<E>(&self) -> Vec<E::Model>
    where
        E: EntityTrait,
        E::Model: PartialEq + Debug + Send + Sync,
    {
        let online = self.online();
        assert!(!online.is_empty(), "no device is online");
        let ok = try_eventually(self.inner.timeout, || {
            let online = online.clone();
            async move { converged::<E>(&online).await.is_some() }
        })
        .await;
        if let Some(rows) = converged::<E>(&online).await
            && ok
        {
            return rows;
        }
        let mut report = String::new();
        for d in &online {
            report.push_str(&format!("\n  {}: {:?}", d.name(), d.rows::<E>().await));
        }
        panic!(
            "devices did not converge on `{}` within {:?}:{report}",
            E::default().table_name(),
            self.inner.timeout
        );
    }

    /// Stop every engine. Optional (they die with the runtime), but makes
    /// the order of teardown explicit in tests that check logs or files.
    pub async fn shutdown(&self) {
        for d in self.online() {
            d.go_offline_for_good().await;
        }
    }
}

async fn converged<E>(devices: &[Device]) -> Option<Vec<E::Model>>
where
    E: EntityTrait,
    E::Model: PartialEq + Send + Sync,
{
    let first = devices.first()?.rows::<E>().await;
    for d in &devices[1..] {
        if d.rows::<E>().await != first {
            return None;
        }
    }
    Some(first)
}
