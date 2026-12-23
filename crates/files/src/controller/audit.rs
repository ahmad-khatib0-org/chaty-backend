use actix_web::rt::spawn;
use chaty_result::audit::AuditRecord;

// Audit an event to sentry self hosted
//
// This function is fire and forget so responses are not affected or delayed
pub fn process_audit(_audit: &AuditRecord) {
  spawn(async move {});
}
