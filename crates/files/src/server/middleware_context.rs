use std::rc::Rc;

use actix_web::{
  Error, HttpMessage, HttpRequest,
  body::{BoxBody, MessageBody},
  dev::{Service, ServiceRequest, ServiceResponse, Transform, forward_ready},
};
use chaty_result::{build_context, context::Context};
use futures_util::future::{LocalBoxFuture, Ready, ready};

pub fn context_from_actix(req: &HttpRequest) -> Context {
  let get =
    |key: &str| req.headers().get(key).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();

  // `:path` isn't a real header in Actix — use the request path
  let get_path = |key: &str| {
    if key == ":path" { req.path().to_string() } else { get(key) }
  };

  build_context(get_path)
}

pub struct ContextMiddleware;

impl<S, B> Transform<S, ServiceRequest> for ContextMiddleware
where
  S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error> + 'static,
  B: MessageBody + 'static,
{
  type Response = ServiceResponse<BoxBody>;
  type Error = Error;
  type Transform = ContextMiddlewareService<S>;
  type InitError = ();
  type Future = Ready<Result<Self::Transform, Self::InitError>>;

  fn new_transform(&self, service: S) -> Self::Future {
    ready(Ok(ContextMiddlewareService { service: Rc::new(service) }))
  }
}

pub struct ContextMiddlewareService<S> {
  service: Rc<S>,
}

impl<S, B> Service<ServiceRequest> for ContextMiddlewareService<S>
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
      let ctx = context_from_actix(req.request());
      req.extensions_mut().insert(ctx);

      let res = service.call(req).await?;
      Ok(res.map_into_boxed_body())
    })
  }
}
