//! DELETE ME, or better, keep and extend. Multi-device sync tests.
//!
//! Every device here is a real WaveSyncDB engine with its own database,
//! syncing over loopback (see marea's `docs/testing.md`). These tests catch
//! what unit tests cannot: a column that does not sync, a repository that
//! reads the wrong table, an entity left out of the registry.
#![cfg(not(target_arch = "wasm32"))]

use data::entities::item;
use dioxus::prelude::*;
use marea_test::Mesh;

fn mesh() -> Mesh {
    // `data::REGISTRY` is the same registry the app's `SyncProvider` creates
    // its tables from. An entity missing there is missing here too.
    Mesh::builder().registry(data::REGISTRY).build()
}

fn row(id: &str, title: &str) -> item::Model {
    item::Model {
        id: id.into(),
        title: title.into(),
        done: false,
        created_at: chrono::Utc::now().to_rfc3339(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_item_added_on_one_device_reaches_the_others() {
    let mesh = mesh();
    let phone = mesh.device("phone").await;
    let laptop = mesh.device("laptop").await;

    phone.save(&row("a", "milk")).await.unwrap();

    laptop.wait_for::<item::Entity, _>("a", |i| i.title == "milk").await;
    mesh.assert_converged::<item::Entity>().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_item_added_offline_syncs_when_the_device_reconnects() {
    let mesh = mesh();
    let phone = mesh.device("phone").await;
    let laptop = mesh.device("laptop").await;

    phone.go_offline().await;
    phone.save(&row("b", "bread")).await.unwrap();
    phone.go_online().await;

    laptop.wait_for::<item::Entity, _>("b", |_| true).await;
}

/// A screen-sized piece of UI over the app's own repository.
#[allow(non_snake_case)]
fn Remaining() -> Element {
    let items = data::repo::use_items();
    rsx! {
        p { "remaining: {items.remaining()}" }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_repository_shows_writes_from_another_device() {
    let mesh = mesh();
    let phone = mesh.device("phone").await;
    let laptop = mesh.device("laptop").await;

    let mut screen = laptop.render(Remaining);
    screen.wait_for_text("remaining: 0").await;

    phone.save(&row("c", "eggs")).await.unwrap();
    screen.wait_for_text("remaining: 1").await;
}
