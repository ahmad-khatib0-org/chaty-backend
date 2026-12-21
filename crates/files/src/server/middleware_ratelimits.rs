use std::sync::Arc;

use actix_web::HttpRequest;
use async_trait::async_trait;
use chaty_cache::Cache;
use chaty_config::{ApiRatelimitOverride, Ratelimit, config};
use chaty_ratelimits::ratelimiter::RatelimitResolver;
use chaty_result::context::Context;

pub struct ActixRatelimits {
  pub cache: Arc<Cache>,
}

fn get_bucket_overrides(
  bucket: &str,
  default: Ratelimit,
  overrides: Vec<&ApiRatelimitOverride>,
) -> Ratelimit {
  // When several overrides match, use the most permissive one
  // E,g
  // overrides:
  // - key: "level-1-user"
  //   overrides:
  //     "channels/<id>/post": [10, 10]
  // - key: "level-2-admin"
  //   overrides:
  //     "channels/<id>/post": [100, 10]
  //   user (in db) has ratelimit_overrides: ["level-1-user", "level-2-admin"].
  //
  // For bucket channels/<id>/post:
  //     level-1 → [10, 10] → rate 1 req/s
  //     level-2 → [100, 10] → rate 10 req/s
  // max_by picks level-2 → [100, 10] ✅

  overrides
    .into_iter()
    .filter_map(|o| o.overrides.get(bucket).copied())
    .max_by(|(a_limit, a_window), (b_limit, b_window)| {
      // Why not a_limit * a_window vs b_limit * b_window?
      //
      // That would compare total requests per full window squared — mathematically meaningless
      // for rate. It answers a different question ("which pair has more limit×window"),
      // not "which allows more requests per second."
      //
      // Example:
      //     A: [10, 1] → 10 req/s
      //     B: [50, 60] → 0.83 req/s
      // Correct comparison:
      //     A: 10 * 60 = 600
      //     B: 50 * 1 = 50
      //     600 > 50 → A wins ✅
      // Wrong comparison (limit * own window):
      //     A: 10 * 1 = 10
      //     B: 50 * 60 = 3000
      //     3000 > 10 → B wins ❌ (wrong — B is much slower per second)
      //
      // TL;DR
      // a_limit * b_window vs b_limit * a_window is just
      // a_limit/a_window vs b_limit/b_window with fractions cleared.
      // It compares rates (requests per second). Comparing limit * own window would be nonsense.
      (a_limit * b_window).cmp(&(b_limit * a_window))
    })
    .unwrap_or(default)
}

#[async_trait(?Send)]
impl RatelimitResolver<HttpRequest> for ActixRatelimits {
  async fn resolve_bucket<'r>(
    &self,
    req: &'r HttpRequest,
    _ctx: Option<&Context>,
  ) -> (&'r str, Option<&'r str>) {
    let _method = req.method();
    let path = req.path();

    let segs: Vec<&str> = path.trim_matches('/').split('/').collect();
    match (segs.get(0).copied(), segs.get(1).copied(), segs.get(2).copied()) {
      (Some("users"), Some(id), Some("default_avatar")) => ("users/<id>/default_avatar", Some(id)),
      _ => ("fallback", None),
    }
  }

  async fn resolve_bucket_limit(&self, bucket: &str, ctx: Option<&Context>) -> (u32, u32) {
    let config = config().await;
    let default: &Ratelimit =
      &config.api.ratelimits.defaults.get(bucket).unwrap_or(&config.api.ratelimits.fallback);

    let user_ratelimit_overrides: Vec<String> = match ctx {
      Some(c) => {
        let uid = c.session().user_id;
        self
          .cache
          .users_get_by_id(&uid)
          .await
          .ok()
          .flatten()
          .map(|u| u.ratelimit_overrides)
          .unwrap_or_default()
      }
      None => Vec::new(),
    };

    if !user_ratelimit_overrides.is_empty() {
      let applicable_overrides: Vec<&ApiRatelimitOverride> = config
        .api
        .ratelimits
        .overrides
        .iter()
        .filter(|o| user_ratelimit_overrides.contains(&o.key))
        .collect();
      get_bucket_overrides(bucket, *default, applicable_overrides)
    } else {
      *default
    }
  }

  fn apply_bucket(&self, bucket: &str, resource: Option<&str>) -> String {
    if let Some(rss) = resource { bucket.replace("<id>", rss) } else { bucket.to_string() }
  }
}
