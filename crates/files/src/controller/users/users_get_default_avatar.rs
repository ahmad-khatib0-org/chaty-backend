use actix_web::http::header::ContentType;
use actix_web::{HttpMessage, HttpResponse};
use actix_web::{
  HttpRequest, Responder,
  web::{Data, Path},
};
use std::{sync::Arc, time::Instant};

use chaty_result::{
  audit::{AuditRecord, EventName, EventStatus},
  context::Context,
};

use crate::{controller::audit::process_audit, server::observability::MetricsCollector};

pub const CACHE_CONTROL: &str = "public, max-age=31536000, immutable";

pub async fn users_get_default_avatar(
  req: HttpRequest,
  path: Path<String>,
  metrics: Data<MetricsCollector>,
) -> impl Responder {
  let start = Instant::now();
  let uid: &str = path.as_str();

  let path_name = "files.users.users_get_default_avatar";

  let ctx = req.extensions().get::<Context>().cloned();

  let mut audit =
    ctx.map(|c| AuditRecord::new(Arc::new(c), EventName::UsersGetDefaultAvatar, EventStatus::Fail));

  let bytes: Vec<u8> = match uid.chars().last().unwrap_or('_') {
    '0' | '1' | '2' | '3' | 'S' | 'Z' => include_bytes!("avatars/2.png").to_vec(),
    '4' | '5' | '6' | '7' | 'T' => include_bytes!("avatars/3.png").to_vec(),
    '8' | '9' | 'A' | 'B' => include_bytes!("avatars/4.png").to_vec(),
    'C' | 'D' | 'E' | 'F' | 'V' => include_bytes!("avatars/5.png").to_vec(),
    'G' | 'H' | 'J' | 'K' | 'W' => include_bytes!("avatars/6.png").to_vec(),
    'M' | 'N' | 'P' | 'Q' | 'X' => include_bytes!("avatars/7.png").to_vec(),
    _ => include_bytes!("avatars/1.png").to_vec(),
  };

  let request_duration = start.elapsed().as_secs_f64();
  metrics.observe_request_duration(path_name, request_duration);
  metrics.record_users_get_default_avatar_success();

  if let Some(ref mut a) = audit {
    a.success();
    process_audit(a);
  }

  HttpResponse::Ok()
    .content_type(ContentType::png())
    .insert_header(("Cache-Control", CACHE_CONTROL))
    .body(bytes)
}
