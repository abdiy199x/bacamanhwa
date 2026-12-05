//! Rate limiter — token bucket + circuit breaker.
//!
//! DUA bucket terpisah (wajib, bukan optimasi):
//! - Global:   4 req/detik  (di bawah batas MangaDex ~5/dtk)
//! - At-home: 35 req/menit  (di bawah batas MangaDex 40/mnt)
//!
//! Keduanya di-share lewat `Arc` ke seluruh handler. Token bucket dipilih
//! karena memberi burst kecil yang wajar (mis. katalog + detail bersamaan)
//! tapi tetap membatasi rata-rata jangka panjang.
//!
//! Circuit breaker: setelah 3x 429 berturut-turut, semua panggilan upstream
//! ditahan 60 detik (mengembalikan UPSTREAM_RATE_LIMITED) — mencegah 403
//! ban IP karena terus menembak saat sudah dibatasi.

use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

#[derive(Debug)]
struct BucketState {
    tokens: f64,
    last_refill: Instant,
}

/// Token bucket async. `acquire()` menunggu sampai 1 token tersedia.
#[derive(Debug)]
pub struct TokenBucket {
    capacity: f64,
    refill_per_sec: f64,
    state: Mutex<BucketState>,
}

impl TokenBucket {
    pub fn new(capacity: f64, refill_per_sec: f64) -> Self {
        Self {
            capacity,
            refill_per_sec,
            state: Mutex::new(BucketState {
                tokens: capacity, // mulai penuh — burst awal diizinkan
                last_refill: Instant::now(),
            }),
        }
    }

    /// Bucket global MangaDex: kapasitas 4, isi ulang 4/detik.
    pub fn global_mangadex(rps: f64) -> Self {
        Self::new(rps, rps)
    }

    /// Bucket at-home: kapasitas 35, isi ulang 35/60 per detik.
    pub fn athome_mangadex(rpm: f64) -> Self {
        Self::new(rpm, rpm / 60.0)
    }

    /// Bucket karakter MT: kapasitas 100.000 karakter/menit
    /// (lihat desain translate §2.5). Dipakai TranslationService
    /// sebelum memanggil provider MT.
    pub fn mt_chars() -> Self {
        Self::new(100_000.0, 100_000.0 / 60.0)
    }

    pub async fn acquire(&self) {
        self.acquire_n(1.0).await
    }

    /// Ambil `n` token. Bila `n` melebihi kapasitas bucket, ambil
    /// sebanyak kapasitas (kuras bucket) lalu lanjut — jangan menunggu
    /// selamanya untuk permintaan yang lebih besar dari bucket.
    pub async fn acquire_n(&self, n: f64) {
        let want = n.min(self.capacity).max(1.0);
        loop {
            let wait = {
                let mut state = self.state.lock().await;
                let now = Instant::now();
                let elapsed = now.duration_since(state.last_refill).as_secs_f64();
                state.tokens =
                    (state.tokens + elapsed * self.refill_per_sec).min(self.capacity);
                state.last_refill = now;
                if state.tokens >= want {
                    state.tokens -= want;
                    return;
                }
                // Token kurang dari `want`: tunggu sampai cukup.
                Duration::from_secs_f64((want - state.tokens) / self.refill_per_sec)
            };
            tokio::time::sleep(wait).await;
        }
    }
}

/// Circuit breaker sederhana untuk upstream MangaDex.
#[derive(Debug)]
pub struct CircuitBreaker {
    consecutive_429: Mutex<u32>,
    opened_until: Mutex<Option<Instant>>,
    failure_threshold: u32,
    cooldown: Duration,
}

impl CircuitBreaker {
    pub fn new() -> Self {
        Self {
            consecutive_429: Mutex::new(0),
            opened_until: Mutex::new(None),
            failure_threshold: 3,
            cooldown: Duration::from_secs(60),
        }
    }

    /// true bila breaker terbuka (tahan panggilan upstream).
    pub async fn is_open(&self) -> bool {
        let mut opened = self.opened_until.lock().await;
        match *opened {
            Some(until) if Instant::now() < until => true,
            Some(_) => {
                // Cooldown habis — tutup lagi, beri satu kesempatan.
                *opened = None;
                *self.consecutive_429.lock().await = 0;
                false
            }
            None => false,
        }
    }

    /// Sisa waktu tahan (detik), untuk header Retry-After / pesan error.
    pub async fn retry_after_seconds(&self) -> u64 {
        match *self.opened_until.lock().await {
            Some(until) => until
                .saturating_duration_since(Instant::now())
                .as_secs()
                .max(1),
            None => 1,
        }
    }

    pub async fn record_success(&self) {
        *self.consecutive_429.lock().await = 0;
    }

    pub async fn record_rate_limited(&self) {
        let mut count = self.consecutive_429.lock().await;
        *count += 1;
        if *count >= self.failure_threshold {
            *self.opened_until.lock().await = Some(Instant::now() + self.cooldown);
            tracing::warn!(
                "circuit breaker MangaDex TERBUKA selama {} dtk setelah {}x 429 berturut-turut",
                self.cooldown.as_secs(),
                *count
            );
        }
    }
}

/// Semua pembatas yang di-share aplikasi. Dibangun sekali di main.rs.
#[derive(Debug)]
pub struct Limiters {
    pub global: Arc<TokenBucket>,
    pub athome: Arc<TokenBucket>,
    pub breaker: Arc<CircuitBreaker>,
    /// Bucket karakter MT (100.000 karakter/menit) + breaker MT.
    /// Dipakai TranslationService; TIDAK dipakai jalur MangaDex.
    pub mt: Arc<TokenBucket>,
    pub mt_breaker: Arc<CircuitBreaker>,
}

impl Limiters {
    pub fn new(global_rps: f64, athome_rpm: f64) -> Self {
        Self {
            global: Arc::new(TokenBucket::global_mangadex(global_rps)),
            athome: Arc::new(TokenBucket::athome_mangadex(athome_rpm)),
            breaker: Arc::new(CircuitBreaker::new()),
            mt: Arc::new(TokenBucket::mt_chars()),
            mt_breaker: Arc::new(CircuitBreaker::new()),
        }
    }
}
