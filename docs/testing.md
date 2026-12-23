# Testing marea apps

Three layers, from cheapest to most realistic. Use the cheapest that can
fail for the reason you care about.

| Layer | What runs | Where |
|---|---|---|
| Domain | plain Rust, no I/O | `crates/domain` unit tests |
| Repository / screen on one device | an in-process engine, no peers | `marea-test` with one device |
| Several devices | real engines syncing over loopback | `marea-test` with a `Mesh` |

## marea-test

`marea-test` simulates the devices of one account on one machine. Each
`Device` is a real native WaveSyncDB node: its own SQLite file, its own
libp2p engine, the same capture → gossip → apply → CRDT-merge path a phone
runs. Devices dial each other's loopback addresses directly, so tests work
without multicast (CI runners) and without a relay.

```toml
# crates/data/Cargo.toml
[dev-dependencies]
marea-test = { workspace = true }
tokio = { workspace = true }
```

```rust
use marea_test::Mesh;

#[tokio::test(flavor = "multi_thread")] // the engines need a multi-threaded runtime
async fn an_item_added_on_the_phone_reaches_the_laptop() {
    let mesh = Mesh::builder().registry(crate::REGISTRY).build();
    let phone = mesh.device("phone").await;
    let laptop = mesh.device("laptop").await;

    phone.save(&item("a", "milk")).await.unwrap();

    laptop.wait_for::<item::Entity, _>("a", |m| m.title == "milk").await;
    mesh.assert_converged::<item::Entity>().await;
}
```

### What you can simulate

| Situation | Call |
|---|---|
| N devices of one account | `mesh.device(name)`, `mesh.devices(n)` |
| Airplane mode: local writes allowed, nothing in or out | `device.go_offline()` / `device.go_online()` |
| App relaunch (same file, engine restarted) | `device.restart()` |
| A device that joins late and must catch up | `mesh.device(..)` after the writes |
| Another account, even on the same app topic | a second `Mesh` with `.topic(same)` and another `.passphrase(..)` |
| Engine roles from wavesyncdb 0.11 (member relay, mailbox host, …) | `.customize(\|b\| b.with_member_relay(true))` |

### Assertions

- `mesh.assert_converged::<E>()`: waits until every online device holds
  exactly the same rows (ordered by primary key), returns them, and on
  timeout panics with each device's rows.
- `mesh.wait_connected()`: every online device has verified every other one
  as a group member.
- `device.wait_for::<E, _>(pk, |row| ..)` and `device.wait_gone::<E>(pk)`.
- `marea_test::eventually(what, timeout, || async { .. })` for anything else.

Sync is eventual, so never `sleep` and then assert presence. Wait for the
condition. To assert *absence* (isolation, offline), a short sleep followed
by `is_none()` is the only option. Keep it to a few seconds.

### Screens

`device.render(MyScreen)` mounts a component with the device's `SyncHandle`
in context, exactly as `SyncProvider` provides it. Repositories,
`use_synced_table` and `use_context::<SyncHandle>()` work unchanged. Assert on
the rendered HTML:

```rust
let mut screen = laptop.render(ItemsScreen);
phone.save(&item("a", "bread")).await?;
screen.wait_for_text("bread").await;
```

Components that need more context (toasts, auth) take it through
`device.render_with(MyScreen, |dom| dom.with_root_context(ctx))`.

### Writing through app code

`device.handle()` is a `SyncHandle`. Anything the app does through
`SyncHandleExt` (or a repository built on it) can run against a device
as-is, which is the point: test the app's own write path, not a
test-only one.

### Defaults

- Each mesh gets a unique topic and a random passphrase, so tests run in
  parallel without seeing each other.
- `sync_interval` is 1 s (apps use far longer), so missed gossip is repaired
  within a test's patience. `timeout` is 30 s for every mesh-level wait.
- mDNS is off; `.mdns(true)` turns it on as well.

### Limits

- Native engines only. The browser (`WebSyncClient`) half is not simulated.
- No relay: WAN paths (relay circuits, rendezvous, the mailbox) need a real
  relay; see WaveSyncDB's `tests-e2e`.
- "Offline" is an isolated topic, not a dropped socket: the device runs
  alone. It reproduces the data path of being offline, not the network
  failure modes on the way there.
