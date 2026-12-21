use std::{
  io::{Error as StdErr, ErrorKind},
  rc::Rc,
};

use actix_web::{
  Error, HttpMessage, HttpRequest, HttpResponse,
  body::{BoxBody, MessageBody},
  dev::{Service, ServiceRequest, ServiceResponse, Transform, forward_ready},
  http::header::{HeaderName, HeaderValue},
  web::Data,
};
use chaty_config::config;
use chaty_result::{
  context::Context,
  errors::{ErrorType, InternalError},
};
use futures_util::future::{LocalBoxFuture, Ready, ready};

use crate::ratelimiter::{
  RatelimitInformation, RatelimitStorage as BaseStorage, Ratelimiter, RequestKind,
};

#[derive(Debug, Clone)]
pub struct ActixRequestKind;

impl RequestKind for ActixRequestKind {
  type R<'a> = HttpRequest;
}

pub type RatelimitStorage = BaseStorage<ActixRequestKind>;

pub struct RatelimitMiddleware;

impl<S, B> Transform<S, ServiceRequest> for RatelimitMiddleware
where
  S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error> + 'static,
  B: MessageBody + 'static,
{
  type Response = ServiceResponse<BoxBody>;
  type Error = Error;
  type Transform = RateLimitMiddlewareService<S>;
  type InitError = ();
  type Future = Ready<Result<Self::Transform, Self::InitError>>;

  fn new_transform(&self, service: S) -> Self::Future {
    ready(Ok(RateLimitMiddlewareService { service: Rc::new(service) }))
  }
}

pub struct RateLimitMiddlewareService<S> {
  service: Rc<S>,
}

impl<S, B> Service<ServiceRequest> for RateLimitMiddlewareService<S>
where
  S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error> + 'static,
  B: MessageBody + 'static,
{
  type Response = ServiceResponse<BoxBody>;
  type Error = Error;
  type Future = LocalBoxFuture<'static, Result<Self::Response, Self::Error>>;

  forward_ready!(service);

  fn call(&self, req: ServiceRequest) -> Self::Future {
    let service = self.service.clone();
    Box::pin(async move {
      let storage = req
        .app_data::<Data<RatelimitStorage>>()
        .expect(
          &InternalError::new(
            "core.ratelimits.actix".to_string(),
            Box::new(StdErr::new(ErrorKind::InvalidData, "Ratelimit is missing from app_data")),
            ErrorType::InternalError,
            false,
            "Ratelimit is missing from app_data".to_string(),
          )
          .to_string(),
        )
        .clone();

      let identifier = get_identifier(&req).await;
      let (bucket, resource, limit, window) = get_bucket_info(&req, &storage).await;

      let result = Ratelimiter::from(
        &identifier,
        limit,
        window,
        (&storage.resolver.apply_bucket(&bucket, resource.as_deref()), resource.as_deref()),
        &storage.cache,
      )
      .await;

      // On failure -> 429 immediately
      if let Err(rl) = &result {
        let body =
          serde_json::to_vec(&RatelimitInformation::Failure { retry_after: rl.reset }).unwrap();
        return Ok(
          req
            .into_response(
              HttpResponse::TooManyRequests()
                .insert_header(("X-RateLimit-Limit", rl.limit.to_string()))
                .insert_header(("X-RateLimit-Bucket", rl.key.to_string()))
                .insert_header(("X-RateLimit-Remaining", rl.remaining.to_string()))
                .insert_header(("X-RateLimit-Reset-After", rl.reset.to_string()))
                .content_type("application/json")
                .body(body),
            )
            .map_into_boxed_body(),
        );
      }

      let rl = result.unwrap();
      let mut res = service.call(req).await?;
      let headers = res.response_mut().headers_mut();
      headers.insert(
        HeaderName::from_static("x-ratelimit-limit"),
        HeaderValue::from_str(&rl.limit.to_string()).unwrap(),
      );
      headers.insert(
        HeaderName::from_static("x-ratelimit-bucket"),
        HeaderValue::from_str(&rl.key.to_string()).unwrap(),
      );

      headers.insert(
        HeaderName::from_static("x-ratelimit-remaining"),
        HeaderValue::from_str(&rl.remaining.to_string()).unwrap(),
      );
      headers.insert(
        HeaderName::from_static("x-ratelimit-reset-after"),
        HeaderValue::from_str(&rl.reset.to_string()).unwrap(),
      );

      Ok(res.map_into_boxed_body())
    })
  }
}

pub async fn ratelimit_info(storage: Data<RatelimitStorage>, req: HttpRequest) -> HttpResponse {
  let ctx = req.extensions().get::<Context>().cloned();
  let identifier = if let Some(ref u) = ctx { u.session().user_id } else { to_real_ip(&req).await };

  let (bucket, resource) = storage.resolver.resolve_bucket(&req, ctx.as_ref()).await;
  let (limit, window) = storage.resolver.resolve_bucket_limit(bucket, ctx.as_ref()).await;

  let rl = Ratelimiter::from(
    &identifier,
    limit,
    window,
    (&storage.resolver.apply_bucket(bucket, resource), resource),
    &storage.cache,
  )
  .await;

  match rl {
    Ok(rl) => HttpResponse::Ok().json(RatelimitInformation::Success(rl)),
    Err(rl) => {
      HttpResponse::TooManyRequests().json(RatelimitInformation::Failure { retry_after: rl.reset })
    }
  }
}

async fn get_identifier(req: &ServiceRequest) -> String {
  // clone user_id out; drop the extensions borrow BEFORE any await
  let user_id: Option<String> = {
    let ext = req.extensions();
    ext.get::<Context>().map(|c| c.session().user_id.clone())
  };

  if let Some(id) = user_id {
    if !id.is_empty() {
      return id;
    }
  }
  to_real_ip(req.request()).await
}
/// Returns bucket, resource, limit, window
async fn get_bucket_info<'a>(
  req: &'a ServiceRequest,
  storage: &'a Data<RatelimitStorage>,
) -> (String, Option<String>, u32, u32) {
  // 1. Clone Context out (Arc/Context clone), then drop `ext` before awaiting
  let ctx_owned: Option<Context> = {
    let ext = req.extensions();
    ext.get::<Context>().cloned()
  };

  let ctx_ref = ctx_owned.as_ref();

  // 2. Await using owned Context; no RefCell borrow held across await
  let (bucket, resource) = storage.resolver.resolve_bucket(req.request(), ctx_ref).await;
  let (limit, window) = storage.resolver.resolve_bucket_limit(bucket, ctx_ref).await;

  (bucket.to_string(), resource.map(|r| r.to_string()), limit, window)
}

/// Fallback IP from the TCP connection (no proxy headers)
pub fn to_ip(request: &HttpRequest) -> String {
  request.connection_info().peer_addr().unwrap_or_default().to_string()
}

/// Find the actual IP of the client, respecting Cloudflare
pub async fn to_real_ip(req: &HttpRequest) -> String {
  if config().await.api.security.trust_cloudflare {
    req
      .headers()
      .get("CF-Connecting-IP")
      .and_then(|value| value.to_str().ok())
      .map(|val| val.to_string())
      .unwrap_or_else(|| to_ip(req))
  } else {
    to_ip(req)
  }
}
