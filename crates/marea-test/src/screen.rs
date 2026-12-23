use std::time::{Duration, Instant};

use dioxus::prelude::*;

use crate::device::Device;

/// A component tree mounted on a simulated [`Device`], the way the app's
/// `SyncProvider` would mount it: the device's `SyncHandle` is in context, so
/// `use_context::<SyncHandle>()`, `use_synced_table` and the app's own
/// repositories work as they do on a phone.
///
/// Rendered to HTML with `dioxus-ssr`: assert on text, not on pixels.
///
/// ```rust,ignore
/// let mut screen = laptop.render(ItemsScreen);
/// phone.save(&item("a", "milk")).await?;
/// screen.wait_for_text("milk").await;
/// ```
pub struct Screen {
    dom: VirtualDom,
    timeout: Duration,
}

impl Device {
    /// Mount `app` on this device. Extra contexts the component needs (a
    /// `Toasts`, an `AuthState`, …) go through [`Device::render_with`].
    pub fn render(&self, app: fn() -> Element) -> Screen {
        self.render_with(app, |dom| dom)
    }

    /// [`render`](Self::render), with a chance to add root contexts first:
    /// `device.render_with(App, |dom| dom.with_root_context(my_ctx))`.
    pub fn render_with(
        &self,
        app: fn() -> Element,
        setup: impl FnOnce(VirtualDom) -> VirtualDom,
    ) -> Screen {
        let dom = VirtualDom::new(app).with_root_context(self.handle());
        let mut dom = setup(dom);
        dom.rebuild_in_place();
        Screen {
            dom,
            timeout: self.mesh_timeout(),
        }
    }
}

impl Screen {
    /// The tree as HTML, as of the last render.
    pub fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    /// Let the tree run for `period`: spawned tasks progress, signals
    /// settle, components re-render.
    pub async fn run_for(&mut self, period: Duration) {
        let deadline = Instant::now() + period;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            // `wait_for_work` never returns when nothing is scheduled, so it
            // is bounded; when it does return, flush the resulting renders.
            if tokio::time::timeout(left, self.dom.wait_for_work())
                .await
                .is_ok()
            {
                self.dom.render_immediate_to_vec();
            }
        }
    }

    /// Run the tree until `check` accepts its HTML, or panic after the mesh
    /// timeout with the last HTML seen.
    pub async fn wait_until(&mut self, what: &str, check: impl Fn(&str) -> bool) {
        let deadline = Instant::now() + self.timeout;
        loop {
            if check(&self.html()) {
                return;
            }
            if Instant::now() >= deadline {
                panic!(
                    "timed out after {:?} waiting for {what}; last render:\n{}",
                    self.timeout,
                    self.html()
                );
            }
            self.run_for(Duration::from_millis(50)).await;
        }
    }

    /// Run the tree until `text` appears in it.
    pub async fn wait_for_text(&mut self, text: &str) {
        self.wait_until(&format!("{text:?} to appear"), |h| h.contains(text))
            .await;
    }

    /// Run the tree until `text` is gone from it.
    pub async fn wait_for_no_text(&mut self, text: &str) {
        self.wait_until(&format!("{text:?} to disappear"), |h| !h.contains(text))
            .await;
    }

    /// Direct access, for driving events or anything else this API lacks.
    pub fn dom(&mut self) -> &mut VirtualDom {
        &mut self.dom
    }
}
