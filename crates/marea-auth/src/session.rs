use serde::{Deserialize, Serialize};

/// Everything a client needs after a successful login. The `psk` field is the
/// long-lived per-user secret that feeds `WaveSyncDbBuilder` as the group
/// passphrase. The `token` is the PocketBase session token (use it as the
/// `Authorization` header for subsequent PocketBase calls).
///
/// Serde field names are part of the on-disk contract: existing apps persist
/// this exact JSON shape via `dioxus-sdk-storage` (`user_id`/`email`/`token`/
/// `psk`, snake_case). Renaming a field logs every existing user out.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthSession {
    pub user_id: String,
    pub email: String,
    pub token: String,
    pub psk: String,
}

/// Redacts `token` and `psk`: the PSK is the sync group key, and a `{:?}` in a
/// log line must not hand it (or a live session token) to whoever reads the
/// logs. `user_id` and `email` stay visible for debugging.
impl std::fmt::Debug for AuthSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthSession")
            .field("user_id", &self.user_id)
            .field("email", &self.email)
            .field("token", &"<redacted>")
            .field("psk", &"<redacted>")
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Locks the persisted JSON shape against the sessions apps already have
    /// on disk (Ascend `ascend_auth_session`, Mediterranea `auth_session`).
    #[test]
    fn serde_shape_is_stable() {
        let json =
            r#"{"user_id":"abc123def456ghi","email":"a@b.es","token":"tok","psk":"deadbeef"}"#;
        let s: AuthSession = serde_json::from_str(json).unwrap();
        assert_eq!(s.user_id, "abc123def456ghi");
        assert_eq!(serde_json::to_string(&s).unwrap(), json);
    }

    #[test]
    fn debug_output_never_contains_the_secrets() {
        let s = AuthSession {
            user_id: "u1".into(),
            email: "a@b.es".into(),
            token: "eyJ.secret-token".into(),
            psk: "deadbeefcafe".into(),
        };
        let shown = format!("{s:?}");
        assert!(shown.contains("u1") && shown.contains("a@b.es"));
        assert!(
            !shown.contains("secret-token") && !shown.contains("deadbeefcafe"),
            "{shown}"
        );
    }
}
