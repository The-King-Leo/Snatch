use governor::{
    clock::DefaultClock,
    state::{InMemoryState, NotKeyed},
    Quota, RateLimiter,
};
use std::num::NonZeroU32;
use std::sync::{Arc, RwLock};

type Limiter = RateLimiter<NotKeyed, InMemoryState, DefaultClock>;

#[derive(Clone)]
pub struct BandwidthThrottle {
    limiter: Arc<RwLock<Option<Arc<Limiter>>>>,
}

impl BandwidthThrottle {
    pub fn new(bytes_per_sec: u64) -> Self {
        let me = Self {
            limiter: Arc::new(RwLock::new(None)),
        };
        me.set_limit(bytes_per_sec);
        me
    }

    pub fn set_limit(&self, bytes_per_sec: u64) {
        let mut guard = self.limiter.write().unwrap();
        if bytes_per_sec == 0 {
            *guard = None;
        } else {
            let capped = bytes_per_sec.clamp(1024, u32::MAX as u64) as u32;
            let quota = Quota::per_second(NonZeroU32::new(capped).unwrap());
            *guard = Some(Arc::new(RateLimiter::direct(quota)));
        }
    }

    pub async fn acquire(&self, bytes: usize) {
        let limiter = self.limiter.read().unwrap().clone();
        if let Some(lim) = limiter {
            let n = NonZeroU32::new(bytes.clamp(1, u32::MAX as usize) as u32).unwrap();
            let _ = lim.until_n_ready(n).await;
        }
    }
}