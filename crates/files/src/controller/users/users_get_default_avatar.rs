use actix_web::{Responder, web::Path};
use serde::Serialize;

use crate::models::{AppResponse, AppResponseData};

#[derive(Serialize)]
pub struct AvatarData {
  pub url: String,
}

pub async fn users_get_default_avatar(path: Path<String>) -> impl Responder {
  let target: &str = path.as_str();
  let url = format!("/users/{}/default_avatar.png", target);
  AppResponse { response: AppResponseData::Data(AvatarData { url }) }
}
