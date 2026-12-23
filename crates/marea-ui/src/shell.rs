//! The app root: providers, auth gate, per-user remount.
//!
//! [`AppShell`] generalizes the root component every marea app used to
//! hand-roll (Mediterranea's `AppShell`, Ascend's `App`, roommates'
//! `AppShell`). In order it:
//!
//! 1. restores the persisted theme **before first paint**,
//! 2. provides theme, persistent auth session/state, push-token and toast
//!    contexts,
//! 3. renders `children` (the app's router) when authenticated — **keyed by
//!    `user_id`**, so switching accounts remounts the whole authed subtree
//!    and per-user resources (WaveSyncDB, storage) re-initialize against the
//!    new user — or the login screen otherwise,
//! 4. mounts the [`ToastHost`](crate::toast::ToastHost).
//!
//! App-specific contexts (Ascend's `CompletionOutcome`, Mediterranea's
//! catalog signals) are provided by the app in its own component *above*
//! `AppShell` — context flows down, so no provider slot is needed. Sync
//! bootstrapping (WaveSyncDB lazy init) lives at the top of the app's
//! `children`, where the app controls registry/reconcile/seed.
//!
//! ```rust,ignore
//! static AUTH: AuthConfig = AuthConfig { /* … */ };
//!
//! #[component]
//! fn App() -> Element {
//!     use_context_provider(|| Signal::new(None::<MyAppContext>));
//!     rsx! {
//!         document::Stylesheet { href: marea_ui::MAREA_CSS }
//!         document::Stylesheet { href: asset!("/assets/tailwind.css") }
//!         AppShell {
//!             auth: &AUTH,
//!             phone_frame: true,          // Ascend-style 430px column
//!             AuthedApp {}                // the app's router + sync boot
//!         }
//!     }
//! }
//! ```

use dioxus::prelude::*;
use marea_auth::{AuthConfig, provide_auth_state, use_persistent_session};

use crate::push::provide_push_token;
use crate::theme::{provide_theme, use_restore_theme};
use crate::toast::{ToastHost, provide_toasts};

#[component]
pub fn AppShell(
    /// The app's static auth configuration (PocketBase URL, PSK domain,
    /// session storage key).
    auth: &'static AuthConfig,
    /// Authed content — the app's `Router` (plus any sync bootstrapping).
    children: Element,
    /// Override the pre-login screen. Defaults to
    /// [`LoginScreen`](crate::auth_screens::LoginScreen) with stock copy —
    /// apps usually pass their branded one.
    #[props(default)]
    login: Option<Element>,
    /// Render everything inside a centered 430px phone column
    /// (`.app-frame--phone`), Ascend's deliberate desktop presentation.
    #[props(default)]
    phone_frame: bool,
) -> Element {
    use_restore_theme();
    provide_theme();

    let session = use_persistent_session(auth);
    let state = provide_auth_state(auth, session);
    use_session_refresh(state);
    provide_push_token();
    provide_toasts();

    let user_id = session().map(|s| s.user_id);

    let content = match user_id {
        // `key` remounts the subtree when the account changes, so per-user
        // resources (WaveSyncDB, per-account DBs) re-initialize.
        Some(uid) => rsx! {
            AuthedSubtree { key: "{uid}", {children} }
        },
        None => match login {
            Some(el) => el,
            None => rsx! {
                crate::auth_screens::LoginScreen {}
            },
        },
    };

    rsx! {
        if phone_frame {
            div { class: "app-frame--phone", {content} }
        } else {
            {content}
        }
        ToastHost {}
    }
}

/// Refresh the token this far ahead of expiry. PocketBase issues 7-day
/// tokens by default, so a session is renewed in its last 2 days.
const REFRESH_MARGIN_SECS: u64 = 2 * 24 * 60 * 60;

/// How often to check. Hourly is plenty against a 2-day margin and costs one
/// JWT parse (no request) while the token is fresh.
const REFRESH_EVERY_MS: u32 = 60 * 60 * 1000;

/// Keep the PocketBase session alive while the app runs: check on mount and
/// hourly, refresh near expiry, and sign out when the server rejects the
/// token. Before this, nothing ever refreshed, so a week after login every
/// authenticated PocketBase call failed while the app still looked signed in.
///
/// The loop belongs to the shell's scope and stops with it. Offline is not
/// signed out: only an explicit 401/403 is.
fn use_session_refresh(auth: marea_auth::AuthState) {
    use_hook(move || {
        spawn(async move {
            loop {
                if auth.session.peek().is_some()
                    && let Err(e) = auth.keep_fresh(REFRESH_MARGIN_SECS).await
                    && !e.is_unauthorized()
                {
                    log::debug!("auth: session refresh deferred: {e}");
                }
                crate::toast::sleep_ms(REFRESH_EVERY_MS).await;
            }
        });
    });
}

/// Exists only to carry the per-user `key` — keyed replacement of this node
/// is what forces the authed subtree to remount on account switch.
#[component]
fn AuthedSubtree(children: Element) -> Element {
    rsx! {
        {children}
    }
}
