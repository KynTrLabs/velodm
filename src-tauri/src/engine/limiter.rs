use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::time::{Duration, Instant};

/// Async Token Bucket rate limiter supporting dynamic rate updates (0 = unlimited).
#[derive(Clone)]
pub struct RateLimiter {
    rate_bps: Arc<AtomicU64>,
    state: Arc<Mutex<BucketState>>,
}

struct BucketState {
    tokens: f64,
    last_refill: Instant,
}

impl RateLimiter {
    pub fn new(rate_bps: u64) -> Self {
        Self {
            rate_bps: Arc::new(AtomicU64::new(rate_bps)),
            state: Arc::new(Mutex::new(BucketState {
                tokens: rate_bps as f64,
                last_refill: Instant::now(),
            })),
        }
    }

    pub fn set_rate(&self, rate_bps: u64) {
        self.rate_bps.store(rate_bps, Ordering::Relaxed);
    }

    pub fn get_rate(&self) -> u64 {
        self.rate_bps.load(Ordering::Relaxed)
    }

    /// Wait until `bytes` tokens are available. Immediately returns if rate == 0.
    pub async fn acquire(&self, bytes: usize) {
        let rate = self.rate_bps.load(Ordering::Relaxed);
        if rate == 0 || bytes == 0 {
            return;
        }

        let needed = bytes as f64;
        loop {
            let sleep_dur = {
                let rate_now = self.rate_bps.load(Ordering::Relaxed);
                if rate_now == 0 {
                    return;
                }
                let mut state = self.state.lock().await;
                let now = Instant::now();
                let elapsed = now.duration_since(state.last_refill).as_secs_f64();
                state.last_refill = now;

                let capacity = (rate_now as f64).max(needed);
                state.tokens = (state.tokens + elapsed * rate_now as f64).min(capacity);

                if state.tokens >= needed {
                    state.tokens -= needed;
                    return;
                }

                let deficit = needed - state.tokens;
                let wait_secs = (deficit / rate_now as f64).clamp(0.005, 0.25);
                Duration::from_secs_f64(wait_secs)
            };
            tokio::time::sleep(sleep_dur).await;
        }
    }
}
