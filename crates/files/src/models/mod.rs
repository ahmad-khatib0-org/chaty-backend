use actix_web::{HttpRequest, HttpResponse, Responder, body::BoxBody, http::StatusCode};
use chaty_result::errors::AppError;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct AppResponse<T> {
  pub response: AppResponseData<T>,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum AppResponseData<T> {
  Error(AppError),
  Data(T),
}

impl<T: Serialize> Responder for AppResponse<T> {
  type Body = BoxBody;

  fn respond_to(self, _req: &HttpRequest) -> HttpResponse<Self::Body> {
    match &self.response {
      AppResponseData::Error(err) => {
        let status =
          StatusCode::from_u16(err.status_code as u16).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        HttpResponse::build(status).json(&self)
      }
      AppResponseData::Data(_) => HttpResponse::Ok().json(&self),
    }
  }
}
