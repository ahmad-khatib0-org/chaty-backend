use chaty_result::errors::BoxedErr;

use crate::server::FilesServer;

mod controller;
mod models;
mod server;

#[actix_web::main]
async fn main() -> Result<(), BoxedErr> {
  let server = FilesServer::new().await?;

  match server.run().await {
    Ok(()) => {}
    Err(err) => println!("an error occurred {err}"),
  }

  Ok(())
}
