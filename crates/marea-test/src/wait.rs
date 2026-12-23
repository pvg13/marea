use std::future::Future;
use std::time::{Duration, Instant};

/// Poll `check` until it returns `true`, or panic with `what` after `timeout`.
///
/// Sync is eventual by nature: nothing in a mesh happens at a moment a test
/// can name, so every cross-device assertion is a wait. Polls back off from
/// 25 ms to 500 ms, so a fast convergence is noticed quickly and a slow one
/// does not spin.
pub async fn eventually<F, Fut>(what: &str, timeout: Duration, check: F)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    if !try_eventually(timeout, check).await {
        panic!("timed out after {timeout:?} waiting for: {what}");
    }
}

/// [`eventually`] without the panic: `true` if `check` passed in time.
pub async fn try_eventually<F, Fut>(timeout: Duration, mut check: F) -> bool
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    let start = Instant::now();
    let mut pause = Duration::from_millis(25);
    loop {
        if check().await {
            return true;
        }
        if start.elapsed() >= timeout {
            return false;
        }
        tokio::time::sleep(pause).await;
        pause = (pause * 2).min(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[tokio::test]
    async fn passes_as_soon_as_the_check_does() {
        let calls = Arc::new(AtomicU32::new(0));
        let c = calls.clone();
        eventually("third poll", Duration::from_secs(5), move || {
            let c = c.clone();
            async move { c.fetch_add(1, Ordering::SeqCst) >= 2 }
        })
        .await;
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn gives_up_after_the_timeout() {
        let start = Instant::now();
        let ok = try_eventually(Duration::from_millis(100), || async { false }).await;
        assert!(!ok);
        assert!(start.elapsed() >= Duration::from_millis(100));
    }

    #[tokio::test]
    #[should_panic(expected = "waiting for: never")]
    async fn eventually_names_what_it_was_waiting_for() {
        eventually("never", Duration::from_millis(50), || async { false }).await;
    }
}
