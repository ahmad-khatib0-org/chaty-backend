mod users_get_default_avatar;

use actix_web::web::{self, ServiceConfig};

use crate::controller::users::users_get_default_avatar::users_get_default_avatar;

pub fn routes(cfg: &mut ServiceConfig) {
  cfg.route("/{target}/default_avatar", web::get().to(users_get_default_avatar));
}
