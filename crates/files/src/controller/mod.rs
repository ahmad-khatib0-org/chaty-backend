pub(crate) mod audit;
mod users;

use actix_web::web::{self, ServiceConfig};

pub fn routes(cfg: &mut ServiceConfig) {
  cfg.service(web::scope("/users").configure(users::routes));
}
