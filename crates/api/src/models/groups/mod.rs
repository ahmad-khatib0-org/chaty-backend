use chaty_proto::GroupsRecipientsGetRequest;
use serde_json::{Value, json};

pub mod groups_create;

pub const GROUPS_NAME_MIN_LENGTH: usize = 1;
pub const GROUPS_NAME_MAX_LENGTH: usize = 255;
pub const GROUPS_DESCRIPTION_MAX_LENGTH: usize = 1000;

// Create an auditable request to be saved
pub fn groups_recipients_get_auditable(req: &GroupsRecipientsGetRequest) -> Value {
  json!({ "channel_id": req.channel_id })
}
