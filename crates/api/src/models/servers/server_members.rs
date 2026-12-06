use chaty_proto::ServerMembersGetRequest;
use serde_json::{Value, json};

//
// get an auditable request to be saved
pub fn server_members_get_auditable(server: &ServerMembersGetRequest) -> Value {
  json!({ "server_id": server.server_id })
}
