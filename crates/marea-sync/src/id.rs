//! [`new_id`]: primary keys for user-minted synced rows.
//!
//! Synced tables need app-minted keys — an auto-increment would collide
//! across devices. A UUIDv7 is unique without coordination like a v4, and
//! additionally sorts by creation time (48-bit millisecond timestamp
//! prefix), which keeps SQLite's primary-key index append-mostly and gives
//! "newest last" ordering for free. Same 36-character hyphenated shape as a
//! v4, so it drops into existing `String` key columns.

/// A fresh time-sortable unique id (`018f…-…`, 36 chars). Works natively and
/// in the browser.
pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_shaped_and_time_ordered() {
        let a = new_id();
        std::thread::sleep(std::time::Duration::from_millis(2));
        let b = new_id();
        assert_ne!(a, b);
        assert_eq!(a.len(), 36);
        assert_eq!(uuid::Uuid::parse_str(&a).unwrap().get_version_num(), 7);
        assert!(a < b, "{a} should sort before {b}");
    }
}
