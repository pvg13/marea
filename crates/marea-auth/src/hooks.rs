//! Dioxus integration: persistent session signal + app-wide auth context.
//!
//! Signal-safety discipline: [`AuthState`] is `Copy`; its async methods do
//! all network work first and only touch the signal with a final `.set()` —
//! no write guard is ever held across an `.await`.

use dioxus::prelude::*;
use dioxus_sdk_storage::{LocalStorage, use_synced_storage};

use crate::config::AuthConfig;
use crate::error::PocketBaseError;
use crate::pocketbase::PocketBase;
use crate::session::AuthSession;

/// Reactive auth-session signal backed by `dioxus-sdk-storage`'s
/// `LocalStorage` — file-backed on native, browser `localStorage` on web.
/// Reads the stored value on first call and writes every subsequent change
/// back automatically.
///
/// We deliberately bypass the SDK's `use_persistent` helper because in 0.7.0
/// it is hardcoded to `SessionStorage` (in-memory on native), which resets on
/// every app restart. `use_synced_storage::<LocalStorage, _>` gives actual
/// cross-restart persistence.
///
/// **Must be called inside a Dioxus component**, after the host binary has
/// invoked `dioxus_sdk_storage::set_dir!()` — otherwise the SDK panics on
/// first access.
pub fn use_persistent_session(cfg: &'static AuthConfig) -> Signal<Option<AuthSession>> {
    use_synced_storage::<LocalStorage, _>(
        cfg.session_storage_key.to_string(),
        || None::<AuthSession>,
    )
}

/// App-wide auth state. The `session` signal is persistent when created via
/// [`use_persistent_session`] — mutating it writes through to storage.
///
/// Every async method is race-safe: a response that arrives after the user
/// logged out, switched account, or logged in again is dropped instead of
/// overwriting the newer state (see [`apply_refresh`]).
#[derive(Clone, Copy)]
pub struct AuthState {
    pub session: Signal<Option<AuthSession>>,
    cfg: &'static AuthConfig,
    /// One client per app, so connections and TLS sessions are reused.
    client: CopyValue<PocketBase>,
    /// Bumped by every login and logout. A login whose response comes back
    /// under a different epoch was superseded and must not apply.
    epoch: CopyValue<u64>,
}

/// Wire up the auth context from a caller-provided signal (normally
/// [`use_persistent_session`], so the session outlives the component and
/// persists). Returns the state it provided.
pub fn provide_auth_state(
    cfg: &'static AuthConfig,
    session: Signal<Option<AuthSession>>,
) -> AuthState {
    use_context_provider(|| AuthState {
        session,
        cfg,
        client: CopyValue::new(PocketBase::new(cfg)),
        epoch: CopyValue::new(0),
    })
}

pub fn use_auth() -> AuthState {
    use_context::<AuthState>()
}

impl AuthState {
    pub fn config(&self) -> &'static AuthConfig {
        self.cfg
    }

    /// This app's PocketBase client (cheap clone of a shared connection
    /// pool). Safe to move into async tasks.
    pub fn client(&self) -> PocketBase {
        self.client.read().clone()
    }

    pub fn is_authenticated(&self) -> bool {
        self.session.read().is_some()
    }

    fn bump_epoch(mut self) -> u64 {
        let mut e = self.epoch.write();
        *e += 1;
        *e
    }

    /// Log in and persist the session. Network first, single `.set()` last.
    ///
    /// If the user logged out (or another login finished) while this one was
    /// in flight, the result is discarded and `Ok(())` is returned: the newer
    /// action wins.
    pub async fn login(mut self, email: &str, password: &str) -> Result<(), PocketBaseError> {
        let started = self.bump_epoch();
        let session = self.client().login(email, password).await?;
        if *self.epoch.peek() == started {
            self.session.set(Some(session));
        }
        Ok(())
    }

    /// Register (optionally with a display name), log in, persist.
    pub async fn register(
        mut self,
        email: &str,
        password: &str,
        name: Option<&str>,
    ) -> Result<(), PocketBaseError> {
        let started = self.bump_epoch();
        let session = self.client().register_named(email, password, name).await?;
        if *self.epoch.peek() == started {
            self.session.set(Some(session));
        }
        Ok(())
    }

    /// Drop the persisted session. Only touches auth state — callers
    /// orchestrate any cross-context teardown (sync engine reset etc.).
    /// Any login or refresh still in flight is discarded when it returns.
    pub fn logout(mut self) {
        self.bump_epoch();
        self.session.set(None);
    }

    /// Refresh the token if it expires within `margin_secs`, persisting the
    /// new session. No-op when there is no session or it is still fresh.
    pub async fn ensure_fresh(mut self, margin_secs: u64) -> Result<(), PocketBaseError> {
        // Clone out — never hold a read guard across the await below.
        let Some(current) = self.session.peek().clone() else {
            return Ok(());
        };
        let started = *self.epoch.peek();
        if let Some(refreshed) = self.client().ensure_fresh(&current, margin_secs).await? {
            let now = self.session.peek().clone();
            if *self.epoch.peek() == started
                && let Some(next) = apply_refresh(&current, now.as_ref(), refreshed)
            {
                self.session.set(Some(next));
            }
        }
        Ok(())
    }

    /// [`ensure_fresh`](Self::ensure_fresh), and sign out if the server
    /// rejects the token (expired beyond refresh, revoked, password changed
    /// elsewhere). Network failures are left alone: offline is not signed out.
    ///
    /// `marea_ui::AppShell` runs this on mount and periodically; call it
    /// yourself only without the shell.
    pub async fn keep_fresh(self, margin_secs: u64) -> Result<(), PocketBaseError> {
        match self.ensure_fresh(margin_secs).await {
            Err(e) if e.is_unauthorized() => {
                log::info!("auth: session rejected by the server, signing out");
                // Only if it is still the session that was rejected.
                if self.session.peek().is_some() {
                    self.logout();
                }
                Err(e)
            }
            other => other,
        }
    }
}

/// Whether a refresh that started from `started_from` may replace `now`.
///
/// Only when nothing changed meanwhile: same account, same token. If the
/// user logged out (`now` is `None`), switched account, or a newer refresh
/// already landed, the late response is stale and dropped. Returns the
/// session to store.
pub fn apply_refresh(
    started_from: &AuthSession,
    now: Option<&AuthSession>,
    refreshed: AuthSession,
) -> Option<AuthSession> {
    let now = now?;
    (now.user_id == started_from.user_id
        && now.token == started_from.token
        && refreshed.user_id == started_from.user_id)
        .then_some(refreshed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(user: &str, token: &str) -> AuthSession {
        AuthSession {
            user_id: user.into(),
            email: format!("{user}@x.es"),
            token: token.into(),
            psk: "psk".into(),
        }
    }

    #[test]
    fn a_refresh_applies_when_nothing_changed() {
        let a = s("a", "t1");
        assert_eq!(
            apply_refresh(&a, Some(&a), s("a", "t2")),
            Some(s("a", "t2"))
        );
    }

    #[test]
    fn a_refresh_that_lands_after_logout_is_dropped() {
        assert_eq!(apply_refresh(&s("a", "t1"), None, s("a", "t2")), None);
    }

    #[test]
    fn a_refresh_for_the_previous_account_is_dropped() {
        assert_eq!(
            apply_refresh(&s("a", "t1"), Some(&s("b", "tb")), s("a", "t2")),
            None
        );
    }

    #[test]
    fn a_refresh_superseded_by_a_newer_token_is_dropped() {
        assert_eq!(
            apply_refresh(&s("a", "t1"), Some(&s("a", "t9")), s("a", "t2")),
            None
        );
    }

    #[test]
    fn a_refresh_answering_for_another_user_is_dropped() {
        let a = s("a", "t1");
        assert_eq!(apply_refresh(&a, Some(&a), s("mallory", "t2")), None);
    }
}
