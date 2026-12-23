//! The sync kit end to end on native: `SyncProvider` opens a real
//! per-account database, `use_table` writes through the safe upsert and reads
//! the row back through the live signal, and the slots render while pending.
#![cfg(not(target_arch = "wasm32"))]

use std::time::Duration;

use dioxus::prelude::*;
use marea_sync::{DbLocator, SyncConfig, SyncProvider, TableRow, new_id, use_table};

mod widget {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};
    use wavesyncdb::SyncEntity;

    #[derive(
        Clone, Debug, PartialEq, Eq, DeriveEntityModel, SyncEntity, Serialize, Deserialize,
    )]
    #[sea_orm(table_name = "widget")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        pub name: String,
        pub count: i32,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}
    impl ActiveModelBehavior for ActiveModel {}
}

/// The registry matches entities by `module_path!()` prefix. In an app the
/// entity crate's `registry_name!()` is exactly that prefix; an integration
/// test is its own crate (`sync_kit`) whose package name is still
/// `marea-sync`, so name the crate directly.
const SYNC: SyncConfig = SyncConfig::new(
    DbLocator::new("MareaSyncKitTest", "kit.db"),
    "marea-sync-kit-test",
    "sync_kit",
);

/// `DbLocator` resolves under the platform data dir (XDG on Linux). Point it
/// at one temp dir for the whole binary — tests run in parallel, so a
/// per-test `set_var` would race — and keep them out of the real home.
fn isolate_data_dir() {
    static DIR: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        // SAFETY: set once, before any test reads it (inside get_or_init).
        unsafe { std::env::set_var("XDG_DATA_HOME", dir.path()) };
        dir
    });
}

#[test]
fn derived_models_are_table_rows() {
    fn assert_row<M: TableRow>() {}
    assert_row::<widget::Model>();
}

#[test]
fn the_pending_slot_renders_until_the_database_is_open() {
    fn app() -> Element {
        rsx! {
            SyncProvider { config: SYNC, user_id: "u1", psk: "p", "never yet" }
        }
    }
    fn app_custom() -> Element {
        rsx! {
            SyncProvider {
                config: SYNC,
                user_id: "u1",
                psk: "p",
                pending: rsx! {
                    p { class: "mine", "opening…" }
                },
                "never yet"
            }
        }
    }
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("gate-pending"), "{html}");
    assert!(!html.contains("never yet"), "{html}");

    let mut dom = VirtualDom::new(app_custom);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("opening…"), "{html}");
}

#[component]
fn Widgets() -> Element {
    let widgets = use_table::<widget::Model>();
    let w = widgets.clone();
    use_hook(move || {
        spawn(async move {
            let id = new_id();
            let row = widget::Model {
                id: id.clone(),
                name: "first".into(),
                count: 1,
            };
            w.save(&row).await.expect("insert");
            // Second save of the same key is an update, not a duplicate.
            w.save(&widget::Model { count: 2, ..row })
                .await
                .expect("update");
        });
    });
    let total: i32 = widgets.all().iter().map(|r| r.count).sum();
    rsx! { "rows={widgets.len()} total={total}" }
}

#[tokio::test(flavor = "multi_thread")]
async fn provider_opens_the_database_and_tables_read_their_own_writes() {
    isolate_data_dir();

    fn app() -> Element {
        rsx! {
            SyncProvider { config: SYNC, user_id: "kituser", psk: "kit-test-psk", Widgets {} }
        }
    }
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();

    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    let mut html = String::new();
    while tokio::time::Instant::now() < deadline {
        let _ = tokio::time::timeout(Duration::from_millis(200), dom.wait_for_work()).await;
        dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
        html = dioxus_ssr::render(&dom);
        assert!(!html.contains("empty-state"), "bootstrap failed: {html}");
        if html.contains("rows=1 total=2") {
            break;
        }
    }
    assert!(html.contains("rows=1 total=2"), "never converged: {html}");
    assert!(
        SYNC.locator().user_db_path("kituser").exists(),
        "the per-account database file must exist"
    );
}

static USER: GlobalSignal<&'static str> = Signal::global(|| "alice");

#[component]
fn Count() -> Element {
    let widgets = use_table::<widget::Model>();
    rsx! { "count={widgets.len()}" }
}

/// Polls the dom until `want` renders (or panics after a minute).
async fn settle(dom: &mut VirtualDom, want: &str) -> String {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        let _ = tokio::time::timeout(Duration::from_millis(200), dom.wait_for_work()).await;
        dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
        let html = dioxus_ssr::render(dom);
        assert!(!html.contains("empty-state"), "bootstrap failed: {html}");
        if html.contains(want) {
            return html;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "never rendered {want:?}: {html}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_accounts_opens_the_other_accounts_database() {
    isolate_data_dir();

    fn app() -> Element {
        let user = USER();
        rsx! {
            SyncProvider { config: SYNC, user_id: user, psk: "kit-switch-{user}",
                if user == "alice" {
                    Widgets {}
                } else {
                    Count {}
                }
            }
        }
    }
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    settle(&mut dom, "rows=1 total=2").await;

    dom.in_runtime(|| *USER.write() = "bob");
    // Bob's subtree is a fresh mount over a fresh file: alice's row is not
    // there.
    settle(&mut dom, "count=").await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    while !SYNC.locator().user_db_path("bob").exists() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "bob db never opened: {}",
            dioxus_ssr::render(&dom)
        );
        let _ = tokio::time::timeout(Duration::from_millis(200), dom.wait_for_work()).await;
        dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
    }
    // Give the table driver time to load whatever is in the file.
    for _ in 0..10 {
        let _ = tokio::time::timeout(Duration::from_millis(100), dom.wait_for_work()).await;
        dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
    }
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("count=0"),
        "alice's row leaked into bob: {html}"
    );
    assert!(SYNC.locator().user_db_path("alice").exists());
}
