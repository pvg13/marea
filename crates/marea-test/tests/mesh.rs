//! The harness's own guarantees, exercised over real engines: if these pass,
//! a mesh is a faithful stand-in for several devices of one account.
#![cfg(not(target_arch = "wasm32"))]

use std::time::Duration;

use marea_sync::SyncHandleExt;
use marea_test::{Mesh, eventually};

mod note {
    use sea_orm::entity::prelude::*;
    use wavesyncdb::SyncEntity;

    #[derive(
        Clone,
        Debug,
        PartialEq,
        Eq,
        DeriveEntityModel,
        SyncEntity,
        serde::Serialize,
        serde::Deserialize,
    )]
    #[sea_orm(table_name = "notes")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        pub body: String,
        pub pinned: bool,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}
    impl ActiveModelBehavior for ActiveModel {}
}

fn n(id: &str, body: &str) -> note::Model {
    note::Model {
        id: id.into(),
        body: body.into(),
        pinned: false,
    }
}

fn mesh() -> Mesh {
    Mesh::builder().schema(|s| s.register(note::Entity)).build()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_on_one_device_reaches_the_others() {
    let mesh = mesh();
    let devices = mesh.devices(3).await;
    devices[0].save(&n("a", "milk")).await.unwrap();

    let rows = mesh.assert_converged::<note::Entity>().await;
    assert_eq!(rows, vec![n("a", "milk")]);
    for d in &devices {
        assert_eq!(d.get::<note::Entity>("a").await.unwrap().body, "milk");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn devices_connect_to_each_other() {
    let mesh = mesh();
    let devices = mesh.devices(3).await;
    mesh.wait_connected().await;
    for d in &devices {
        assert!(
            d.group_peers() >= 2,
            "{} sees {}",
            d.name(),
            d.group_peers()
        );
        assert!(!d.peer_id().is_empty());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn updates_and_deletes_propagate() {
    let mesh = mesh();
    let phone = mesh.device("phone").await;
    let laptop = mesh.device("laptop").await;

    phone.save(&n("a", "draft")).await.unwrap();
    laptop
        .wait_for::<note::Entity, _>("a", |m| m.body == "draft")
        .await;

    laptop.save(&n("a", "final")).await.unwrap();
    phone
        .wait_for::<note::Entity, _>("a", |m| m.body == "final")
        .await;

    phone.delete::<note::Model>("a").await.unwrap();
    laptop.wait_gone::<note::Entity>("a").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_offline_edits_converge_on_one_answer() {
    let mesh = mesh();
    let phone = mesh.device("phone").await;
    let laptop = mesh.device("laptop").await;
    phone.save(&n("a", "milk")).await.unwrap();
    mesh.assert_converged::<note::Entity>().await;

    phone.go_offline().await;
    laptop.go_offline().await;
    // Full-row upserts stamp every column, so to edit one column a device
    // writes its current row with that column changed.
    let mut on_phone = phone.get::<note::Entity>("a").await.unwrap();
    on_phone.body = "oat milk".into();
    phone.save(&on_phone).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let mut on_laptop = laptop.get::<note::Entity>("a").await.unwrap();
    on_laptop.pinned = true;
    laptop.save(&on_laptop).await.unwrap();

    phone.go_online().await;
    laptop.go_online().await;
    let rows = mesh.assert_converged::<note::Entity>().await;
    // Last writer wins per column; every column was written by both, so the
    // laptop's later full row wins outright. What matters for the harness:
    // both converge on one answer.
    assert_eq!(rows.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn writes_made_offline_sync_when_the_device_comes_back() {
    let mesh = mesh();
    let phone = mesh.device("phone").await;
    let laptop = mesh.device("laptop").await;

    phone.go_offline().await;
    assert!(!phone.is_online());
    phone
        .save(&n("offline", "written in a tunnel"))
        .await
        .unwrap();

    // Offline means offline: the laptop does not get it…
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(laptop.get::<note::Entity>("offline").await.is_none());

    // …until the phone is back.
    phone.go_online().await;
    laptop
        .wait_for::<note::Entity, _>("offline", |m| m.body == "written in a tunnel")
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restarted_device_keeps_its_data_and_catches_up() {
    let mesh = mesh();
    let phone = mesh.device("phone").await;
    let laptop = mesh.device("laptop").await;
    phone.save(&n("a", "before")).await.unwrap();
    mesh.assert_converged::<note::Entity>().await;

    phone.go_offline().await;
    laptop
        .save(&n("b", "while the phone was closed"))
        .await
        .unwrap();
    phone.restart().await;

    assert!(
        phone.get::<note::Entity>("a").await.is_some(),
        "restart lost data"
    );
    phone.wait_for::<note::Entity, _>("b", |_| true).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_accounts_on_the_same_topic_never_see_each_other() {
    let topic = format!("shared-app-topic-{}", std::process::id());
    let alice = Mesh::builder()
        .schema(|s| s.register(note::Entity))
        .topic(topic.clone())
        .passphrase("alice-psk")
        .build();
    let bob = Mesh::builder()
        .schema(|s| s.register(note::Entity))
        .topic(topic)
        .passphrase("bob-psk")
        .mdns(true)
        .build();
    let a = alice.device("alice-phone").await;
    let b = bob.device("bob-phone").await;
    // Point bob straight at alice too: isolation must come from the key, not
    // from the two never finding each other.
    let b2 = bob.device("bob-laptop").await;

    a.save(&n("secret", "alice only")).await.unwrap();
    b.save(&n("bob", "bob only")).await.unwrap();
    b2.wait_for::<note::Entity, _>("bob", |_| true).await;

    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(b.get::<note::Entity>("secret").await.is_none());
    assert!(b2.get::<note::Entity>("secret").await.is_none());
    assert!(a.get::<note::Entity>("bob").await.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn app_code_written_against_sync_handle_runs_on_a_device() {
    let mesh = mesh();
    let phone = mesh.device("phone").await;
    let laptop = mesh.device("laptop").await;

    // What a repository does in an app.
    phone
        .handle()
        .submit_upsert(&n("h", "via handle"))
        .await
        .unwrap();
    laptop
        .wait_for::<note::Entity, _>("h", |m| m.body == "via handle")
        .await;
    laptop
        .handle()
        .delete_row::<note::Model>("h")
        .await
        .unwrap();
    phone.wait_gone::<note::Entity>("h").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_late_joiner_receives_the_existing_history() {
    let mesh = mesh();
    let first = mesh.device("first").await;
    for i in 0..20 {
        first.save(&n(&format!("n{i:02}"), "old")).await.unwrap();
    }
    let late = mesh.device("late").await;
    eventually(
        "the late device has all 20 rows",
        mesh.timeout(),
        || async { late.rows::<note::Entity>().await.len() == 20 },
    )
    .await;
    mesh.assert_converged::<note::Entity>().await;
}

#[test]
#[should_panic(expected = "Mesh needs a schema")]
fn a_mesh_without_a_schema_is_refused() {
    let _ = Mesh::builder().build();
}

mod screens {
    use super::*;
    use dioxus::prelude::*;
    use marea_sync::wavesyncdb::dioxus::{SyncHandle, use_synced_table};

    /// What an app screen looks like: rows from context, rendered live.
    #[allow(non_snake_case)]
    fn NoteList() -> Element {
        let handle = use_context::<SyncHandle>();
        let rows = use_synced_table::<note::Model>(handle);
        rsx! {
            ul {
                for row in rows.read().iter() {
                    li { key: "{row.id}", "{row.body}" }
                }
            }
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_screen_on_one_device_shows_a_write_from_another() {
        let mesh = mesh();
        let phone = mesh.device("phone").await;
        let laptop = mesh.device("laptop").await;

        let mut screen = laptop.render(NoteList);
        phone.save(&n("a", "bread")).await.unwrap();
        screen.wait_for_text("bread").await;

        phone.delete::<note::Model>("a").await.unwrap();
        screen.wait_for_no_text("bread").await;
    }
}
