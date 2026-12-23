//! [`use_ui_action`] — run an async operation from an event handler with
//! `pending` / `error` state, double-submit protection and optional toasts.
//!
//! ```rust,ignore
//! let db = use_db();
//! let save = use_ui_action(move |todo: Todo| async move {
//!     db.submit_upsert(todo.into_active()).await
//! })
//! .with_success("Saved");
//!
//! rsx! {
//!     Button { disabled: save.pending(), onclick: move |_| save.call(draft()), "Save" }
//!     if let Some(e) = save.error() { p { class: "error-banner", "{e}" } }
//! }
//! ```
//!
//! Named `use_ui_action` rather than `use_action` so it doesn't collide
//! with Dioxus 0.7's own `dioxus::prelude::use_action` under the usual
//! `use dioxus::prelude::*; use marea_ui::*;` globs. The Dioxus one is a
//! bare async-state primitive; this one adds what app screens want on top:
//! double-submit protection, a `String` error and toasts.
//!
//! The closure's error type only needs `Display`; failures land in
//! [`UiAction::error`] and, by default, in an error toast — so a failed write
//! is never silently swallowed.

use std::future::Future;
use std::pin::Pin;

use dioxus::core::{Runtime, current_scope_id};
use dioxus::prelude::*;

use crate::toast::Toasts;

type BoxFut = Pin<Box<dyn Future<Output = Result<(), String>>>>;

/// `Copy` handle on an async operation. Obtain via [`use_ui_action`].
pub struct UiAction<A: 'static> {
    run: Callback<A, BoxFut>,
    pending: Signal<bool>,
    error: Signal<Option<String>>,
    success_toast: Signal<Option<String>>,
    error_toast: Signal<bool>,
    toasts: Option<Toasts>,
    scope: ScopeId,
}

impl<A: 'static> Clone for UiAction<A> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<A: 'static> Copy for UiAction<A> {}

impl<A: 'static> PartialEq for UiAction<A> {
    fn eq(&self, other: &Self) -> bool {
        self.pending == other.pending
    }
}

impl<A: 'static> UiAction<A> {
    /// Start the operation with `arg`. Ignored while a previous run is
    /// still pending (double-submit protection). Clears the last error.
    ///
    /// The task is owned by the component that called [`use_ui_action`], so
    /// it survives the clicked button unmounting (e.g. a dialog closing)
    /// and is cancelled only with the owner.
    pub fn call(&self, arg: A) {
        let mut pending = self.pending;
        if *pending.peek() {
            return;
        }
        pending.set(true);
        let mut error = self.error;
        if error.peek().is_some() {
            error.set(None);
        }
        let fut = self.run.call(arg);
        let success = self.success_toast.peek().clone();
        let toast_errors = *self.error_toast.peek();
        let toasts = self.toasts;
        Runtime::current().spawn(self.scope, async move {
            // Nothing is borrowed across this await: every signal is
            // touched only after it resolves.
            let result = fut.await;
            pending.set(false);
            match result {
                Ok(()) => {
                    if let (Some(t), Some(msg)) = (toasts, success) {
                        t.success(msg);
                    }
                }
                Err(e) => {
                    if let (Some(t), true) = (toasts, toast_errors) {
                        t.error(e.clone());
                    }
                    error.set(Some(e));
                }
            }
        });
    }

    /// `true` while a run is in flight (reactive) — bind it to the submit
    /// button's `disabled`.
    pub fn pending(&self) -> bool {
        (self.pending)()
    }

    /// The last run's error message, cleared when a new run starts
    /// (reactive).
    pub fn error(&self) -> Option<String> {
        (self.error)()
    }

    /// Dismiss the stored error (e.g. when the user edits the form).
    pub fn clear_error(&self) {
        let mut e = self.error;
        if e.peek().is_some() {
            e.set(None);
        }
    }

    /// Show a success toast with `message` after each successful run.
    /// Builder-style, meant for the hook call site; applies from the next
    /// run.
    pub fn with_success(self, message: impl Into<String>) -> Self {
        let msg = Some(message.into());
        let mut s = self.success_toast;
        if *s.peek() != msg {
            s.set(msg);
        }
        self
    }

    /// Stop failures from raising an error toast (they still land in
    /// [`error`](Self::error)) — for forms that show the error inline.
    pub fn without_error_toast(self) -> Self {
        let mut t = self.error_toast;
        if *t.peek() {
            t.set(false);
        }
        self
    }
}

/// Wrap an async operation for use from event handlers. A hook — call it
/// unconditionally at the component top. The closure is refreshed every
/// render, so it always sees current props.
///
/// Toasts go through the [`Toasts`] context if one is provided (AppShell
/// provides it); without one they're skipped. By default failures toast and
/// successes don't — see [`UiAction::with_success`] and
/// [`UiAction::without_error_toast`].
pub fn use_ui_action<A, F, Fut, E>(mut f: F) -> UiAction<A>
where
    A: 'static,
    F: FnMut(A) -> Fut + 'static,
    Fut: Future<Output = Result<(), E>> + 'static,
    E: std::fmt::Display + 'static,
{
    let run = use_callback(move |a: A| -> BoxFut {
        let fut = f(a);
        Box::pin(async move { fut.await.map_err(|e| e.to_string()) })
    });
    let pending = use_signal(|| false);
    let error = use_signal(|| None::<String>);
    let success_toast = use_signal(|| None::<String>);
    let error_toast = use_signal(|| true);
    let toasts = try_use_context::<Toasts>();
    let scope = use_hook(current_scope_id);
    UiAction {
        run,
        pending,
        error,
        success_toast,
        error_toast,
        toasts,
        scope,
    }
}
