use std::{sync::Arc, time::Instant};

use chaty_database::UserApiExt;
use chaty_proto::{
  ApiUser, ServerMembersGetRequest, ServerMembersGetResponse, ServerMembersGetResponseData,
  server_members_get_response::Response::{Data, Error},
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
  models::servers::server_members::server_members_get_auditable,
};

pub async fn server_members_get(
  ctr: &ApiController,
  request: Request<ServerMembersGetRequest>,
) -> Result<Response<ServerMembersGetResponse>, Status> {
  let start = Instant::now();
  let ctx = request.extensions().get::<Arc<Context>>().cloned().unwrap();
  let path = "api.servers.server_members_get";
  let req = request.into_inner();

  let mut audit = AuditRecord::new(ctx.clone(), EventName::ServerMembersGet, EventStatus::Fail);

  let req_clone = req.clone();
  let audit_future = spawn(async move { server_members_get_auditable(&req_clone) });
  let audit_slot = Arc::new(Mutex::new(Some(audit_future)));

  let get_audit = || async {
    let mut slot = audit_slot.lock().await;
    let handle = slot.take().expect("audit handle already taken");
    handle.await.unwrap_or_else(|e| json!({ "error": format!("{e}") }))
  };

  let mut audit_clone = audit.clone();
  let return_err = move |e: AppError| async move {
    ctr.metrics.record_server_members_get_failure();
    audit_clone.set_event_parameter(EventParameterKey::Data, get_audit().await);
    process_audit(&audit_clone);
    Response::new(ServerMembersGetResponse { response: Some(Error(e.to_proto())) })
  };

  let ie = |err: BoxedErr| {
    let errors = Some(AppErrorErrors { err: Some(err), ..Default::default() });
    AppError::new(ctx.clone(), path, ERROR_ID_INTERNAL, None, "", Code::Internal.into(), errors)
  };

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

  let members = ctr.nosql_db.server_members_get_members(ctx.clone(), &req.server_id).await;
  if members.is_err() {
    return Ok(return_err(ie(Box::new(members.unwrap_err()))).await);
  }
  let mut members = members.unwrap();

  let user_ids: Vec<String> = members.iter().map(|member| member.user_id.clone()).collect();
  let online_user_ids = ctr.cache.presence_filter_online_users(&user_ids).await;

  let mut users: Vec<ApiUser> = join_all(
    online_user_ids
      .iter()
      .map(|user_id| ctr.cache.users_get_or_insert_by_id(ctx.clone(), &user_id))
      .map(|usr| async {
        let usr = usr.await.unwrap_or_default();
        let is_online = online_user_ids.contains(&usr.id);
        usr.into_user_api(Some(&user), is_online).await
      }),
  )
  .await;

  // Ensure the lists match up exactly.
  members.sort_by(|a, b| a.user_id.cmp(&b.user_id));
  users.sort_by(|a, b| a.id.cmp(&b.id));

  if req.exclude_offline() {
    let mut iter = users.iter();
    members.retain(|_| iter.next().unwrap().online());
    users.retain(|user| user.online());
  }

  audit.set_event_parameter(EventParameterKey::Data, get_audit().await);
  audit.success();
  process_audit(&audit);

  let request_duration = start.elapsed().as_secs_f64();
  ctr.metrics.observe_request_duration("servers.server_members_get", request_duration);
  ctr.metrics.record_server_members_get_success();

  Ok(Response::new(ServerMembersGetResponse {
    response: Some(Data(ServerMembersGetResponseData { members, users })),
  }))
}
