use std::{sync::Arc, time::Instant};

use chaty_database::UserApiExt;
use chaty_proto::{
  ApiUser, GroupsRecipientsGetRequest, GroupsRecipientsGetResponse,
  GroupsRecipientsGetResponseData,
  groups_recipients_get_response::Response::{Data, Error},
};
use chaty_result::{
  audit::{AuditRecord, EventName, EventParameterKey, EventStatus},
  context::Context,
  errors::{AppError, AppErrorErrors, BoxedErr, ERROR_ID_INTERNAL, ErrorType, not_found_error},
};
use futures::future::join_all;
use serde_json::json;
use tokio::{spawn, sync::Mutex};
use tonic::{Code, Request, Response, Status};

use crate::{
  controller::{ApiController, audit::process_audit},
  models::groups::groups_recipients_get_auditable,
};

pub async fn groups_recipients_get(
  ctr: &ApiController,
  request: Request<GroupsRecipientsGetRequest>,
) -> Result<Response<GroupsRecipientsGetResponse>, Status> {
  let start = Instant::now();
  let ctx = request.extensions().get::<Arc<Context>>().cloned().unwrap();
  let path = "api.groups.groups_recipients_get";
  let req = request.into_inner();

  let mut audit = AuditRecord::new(ctx.clone(), EventName::GroupsRecipientsGet, EventStatus::Fail);

  let req_clone = req.clone();
  let audit_future = spawn(async move { groups_recipients_get_auditable(&req_clone) });
  let audit_slot = Arc::new(Mutex::new(Some(audit_future)));

  let get_audit = || async {
    let mut slot = audit_slot.lock().await;
    let handle = slot.take().expect("audit handle already taken");
    handle.await.unwrap_or_else(|e| json!({ "error": format!("{e}") }))
  };

  let mut audit_clone = audit.clone();
  let return_err = move |e: AppError| async move {
    ctr.metrics.record_groups_recipients_get_failure();
    audit_clone.set_event_parameter(EventParameterKey::Data, get_audit().await);
    process_audit(&audit_clone);
    Response::new(GroupsRecipientsGetResponse { response: Some(Error(e.to_proto())) })
  };

  let ie = |err: BoxedErr| {
    let errors = Some(AppErrorErrors { err: Some(err), ..Default::default() });
    AppError::new(ctx.clone(), path, ERROR_ID_INTERNAL, None, "", Code::Internal.into(), errors)
  };

  // Fetch the channel from the database to get its recipients (group members)
  let db_start = Instant::now();
  ctr.metrics.record_db_operation("channels_get_by_id");
  let channel = ctr.nosql_db.channels_get_by_id(ctx.clone(), &req.channel_id).await;
  let db_duration = db_start.elapsed().as_secs_f64();
  ctr.metrics.observe_db_operation_duration("channels_get_by_id", db_duration);

  if channel.is_err() {
    let err = channel.unwrap_err();
    if err.err_type == ErrorType::NoRows {
      return Ok(return_err(not_found_error(ctx.clone(), path, Some(Box::new(err)))).await);
    } else {
      return Ok(return_err(ie(Box::new(err))).await);
    }
  }
  let channel = channel.unwrap();

  let Some(group) = channel.group else {
    let args = (ERROR_ID_INTERNAL, "channel is not a group", Code::InvalidArgument);
    let err = AppError::new(ctx.clone(), path, args.0, None, args.1, args.2.into(), None);
    return Ok(return_err(err).await);
  };

  let user_ids = group.recipients;

  // Fetch the authenticated user (for perspective when converting to ApiUser)
  let cache_start = Instant::now();
  let user = ctr.cache.users_get_or_insert_by_id(ctx.clone(), ctx.session().user_id()).await;
  let cache_duration = cache_start.elapsed().as_secs_f64();
  ctr.metrics.observe_cache_operation_duration("users_get_or_insert_by_id", cache_duration);
  if user.is_err() {
    let err = user.unwrap_err();
    if err.err_type == ErrorType::NoRows {
      return Ok(return_err(not_found_error(ctx.clone(), path, Some(Box::new(err)))).await);
    } else {
      return Ok(return_err(ie(Box::new(err))).await);
    }
  }
  let user = user.unwrap();

  // Get the users from redis
  let online_user_ids = ctr.cache.presence_filter_online_users(&user_ids).await;

  let users: Vec<ApiUser> = join_all(
    user_ids.iter().map(|user_id| ctr.cache.users_get_or_insert_by_id(ctx.clone(), user_id)).map(
      |usr| async {
        let usr = usr.await.unwrap_or_default();
        let is_online = online_user_ids.contains(&usr.id);
        usr.into_user_api(Some(&user), is_online).await
      },
    ),
  )
  .await;

  audit.set_event_parameter(EventParameterKey::Data, get_audit().await);
  audit.success();
  process_audit(&audit);

  let request_duration = start.elapsed().as_secs_f64();
  ctr.metrics.observe_request_duration("groups.groups_recipients_get", request_duration);
  ctr.metrics.record_groups_recipients_get_success();

  Ok(Response::new(GroupsRecipientsGetResponse {
    response: Some(Data(GroupsRecipientsGetResponseData { users })),
  }))
}
