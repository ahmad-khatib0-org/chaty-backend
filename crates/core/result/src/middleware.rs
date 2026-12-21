use std::sync::Arc;

use tonic::{Request, Status};

use crate::{
  context::{Context, Session},
  network::Header,
};

pub fn middleware_context(mut req: Request<()>) -> Result<Request<()>, Status> {
  let m = req.metadata_mut();

  let get = |key: &str| m.get(key).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();

  let context = build_context(get);
  req.extensions_mut().insert(Arc::new(context));
  Ok(req)
}

/// Build a Context from a "header getter" closure.
/// `get` returns the header value as String (or empty if missing).
pub fn build_context<F>(get: F) -> Context
where
  F: Fn(&str) -> String,
{
  let get_int = |key: &str| get(key).parse::<i64>().unwrap_or(0);

  let session = Session {
    id: get(Header::XSessionID.as_str()),
    token: get(Header::Authorization.as_str()),
    created_at: get_int(Header::XSessionCreatedAt.as_str()),
    expires_at: get_int(Header::XSessionExpiresAt.as_str()),
    last_activity_at: get_int(Header::XLastActivityAt.as_str()),
    user_id: get(Header::XUserID.as_str()),
    device_id: get(Header::XDeviceID.as_str()),
  };

  Context::new(
    session,
    get(Header::XRequestID.as_str()),
    get(Header::XIPAddress.as_str()),
    get(Header::XForwardedFor.as_str()),
    get(":path"),
    get(Header::UserAgent.as_str()),
    get(Header::AcceptLanguage.as_str()),
    get(Header::XTimezone.as_str()),
  )
}
