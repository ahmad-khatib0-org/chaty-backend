#[cfg(not(rust_analyzer))]
mod middleware_context;
mod middleware_ratelimits;

use std::sync::Arc;

use actix_cors::Cors;
use actix_web::http::header::HeaderName;
use actix_web::{App, HttpServer, web::Data};
use chaty_cache::Cache;
use chaty_config::config;
use chaty_ratelimits::actix::{RatelimitMiddleware, RatelimitStorage};
use chaty_result::errors::BoxedErr;

use crate::{
  controller::routes,
  server::{middleware_context::ContextMiddleware, middleware_ratelimits::ActixRatelimits},
};

#[derive(Clone)]
pub struct FilesServer {
  pub(super) cache: Arc<Cache>,
  pub(super) storage: Arc<RatelimitStorage>,
}

impl FilesServer {
  pub async fn new() -> Result<FilesServer, BoxedErr> {
    let cache = Arc::new(Cache::new().await?);

    let resolver = ActixRatelimits { cache: cache.clone() };

    let storage = Arc::new(RatelimitStorage::new(resolver, cache.clone()));

    let server = FilesServer { cache, storage };
    Ok(server)
  }

  pub async fn run(&self) -> Result<(), BoxedErr> {
    let config = config().await;
    let storage = self.storage.clone();

    HttpServer::new(move || {
      let cors = Cors::default()
        .allow_any_origin() // or .allowed_origin("http://localhost:3000")
        .allow_any_method()
        .allow_any_header()
        .expose_headers(vec![
          HeaderName::from_static("x-ratelimit-limit"),
          HeaderName::from_static("x-ratelimit-bucket"),
          HeaderName::from_static("x-ratelimit-remaining"),
          HeaderName::from_static("x-ratelimit-reset-after"),
        ])
        .max_age(3600);

      App::new()
        .app_data(Data::new((*storage).clone()))
        .wrap(RatelimitMiddleware)
        .wrap(ContextMiddleware)
        .wrap(cors)
        .configure(routes)
    })
    .bind(config.hosts.files)?
    .run()
    .await?;

    Ok(())
  }
}
