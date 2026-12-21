use std::{
  hash::{DefaultHasher, Hasher},
  ops::Add,
  sync::{Arc, LazyLock},
  time::{Duration, SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use chaty_cache::Cache;
use chaty_result::context::Context;
use deadpool_redis::{
  Connection,
  redis::{ExistenceCheck, Pipeline, SetExpiry, SetOptions},
};
use serde::Serialize;

static IS_TEST_ENV: LazyLock<bool> = LazyLock::new(|| std::env::var("TEST_DB").is_ok());

pub trait RequestKind {
  type R<'a>;
}

#[async_trait(?Send)]
pub trait RatelimitResolver<R>: Send + Sync {
  async fn resolve_bucket<'a>(
    &self,
    request: &'a R,
    ctx: Option<&Context>,
  ) -> (&'a str, Option<&'a str>);

  async fn resolve_bucket_limit(&self, bucket: &str, ctx: Option<&Context>) -> (u32, u32);

  fn apply_bucket(&self, bucket: &str, resource: Option<&str>) -> String;
}

#[derive(Clone)]
pub struct RatelimitStorage<K: RequestKind> {
  pub resolver: Arc<dyn for<'a> RatelimitResolver<K::R<'a>>>,
  pub cache: Arc<Cache>,
}

impl<K: RequestKind> RatelimitStorage<K> {
  pub fn new<R: for<'a> RatelimitResolver<K::R<'a>> + 'static>(
    resolver: R,
    cache: Arc<Cache>,
  ) -> Self {
    Self { resolver: Arc::new(resolver), cache }
  }
}

/// Ratelimit Bucket
#[derive(Clone, Copy, Debug)]
pub struct Entry {
  used: u32,
  reset: u128,
}

/// Get the current time from Unix Epoch as a Duration
fn now() -> Duration {
  SystemTime::now().duration_since(UNIX_EPOCH).expect("time went backwards!")
}

impl Entry {
  pub async fn from(conn: &mut Connection, now: Duration, key: u64, window: u32) -> Entry {
    let expire = now.add(Duration::from_secs(window as u64)).as_millis();

    let (used, _, reset) = Pipeline::new()
      .incr(format!("rl:{key}:used"), 1)
      .set_options(
        format!("rl:{key}:reset"),
        expire as usize,
        SetOptions::default()
          .conditional_set(ExistenceCheck::NX)
          .with_expiration(SetExpiry::EX(window as u64)),
      )
      .get(format!("rl:{key}:reset"))
      .query_async::<(u32, (), u128)>(conn)
      .await
      .ok()
      .unwrap_or((1, (), expire));

    Entry { used, reset }
  }

  /// Check if the entry is expired, and reset it if so
  pub fn is_expired(&mut self, now: Duration, window: u32) {
    let current_time = now.as_millis();
    if current_time > self.reset {
      self.used = 1;
      self.reset = now.add(Duration::from_secs(window as u64)).as_millis();
    }
  }

  /// Save information
  pub async fn save(self, conn: &mut Connection, key: u64) {
    // TODO: track the error
    let _ = Pipeline::new()
      .pexpire_at(format!("rl:{key}:used"), self.reset as i64)
      .pexpire_at(format!("rl:{key}:reset"), self.reset as i64)
      .query_async::<()>(conn)
      .await;
  }

  /// Get remaining units in the bucket
  pub fn get_remaining(&self, now: Duration, limit: u32) -> u32 {
    if now.as_millis() > self.reset {
      limit
    } else {
      (limit.saturating_add(1)).saturating_sub(self.used)
    }
  }

  /// Get how long bucket has until reset
  pub fn left_until_reset(&self, now: Duration) -> u128 {
    self.reset.saturating_sub(now.as_millis())
  }
}

/// Ratelimit Guard
#[derive(Serialize, Debug, Clone, Copy)]
pub struct Ratelimiter {
  pub key: u64,
  pub limit: u32,
  pub window: u32,
  pub remaining: u32,
  pub reset: u128,
}

impl Ratelimiter {
  /// Generate guard from identifier and target bucket
  pub async fn from(
    identifier: &str,
    limit: u32,
    window: u32,
    (bucket, resource): (&str, Option<&str>),
    cache: &Cache,
  ) -> Result<Ratelimiter, Ratelimiter> {
    let mut key = DefaultHasher::new();
    key.write(identifier.as_bytes());
    key.write(bucket.as_bytes());

    if let Some(id) = resource {
      key.write(id.as_bytes());
    }

    let key = key.finish();

    if *IS_TEST_ENV {
      return Ok(Ratelimiter { key, limit, remaining: limit, window, reset: 10000 });
    }

    if window == 0 {
      panic!("Window must be greater than 0 seconds");
    }

    let mut conn = cache
      .get_conn("core.ratelimits.ratelimiter::from")
      .await
      .expect("should get a redis connection");
    let now = now();

    let mut entry = Entry::from(&mut conn, now, key, window).await;
    let remaining = entry.get_remaining(now, limit);
    let reset = entry.left_until_reset(now);

    let mut ratelimiter = Ratelimiter { key, limit, remaining, window, reset };
    if remaining == 0 {
      return Err(ratelimiter);
    }

    entry.is_expired(now, window);
    entry.save(&mut conn, key).await;
    ratelimiter.remaining = ratelimiter.remaining.saturating_sub(1);

    Ok(ratelimiter)
  }
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum RatelimitInformation {
  Success(Ratelimiter),
  Failure { retry_after: u128 },
}
