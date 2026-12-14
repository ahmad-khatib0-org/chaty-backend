use chaty_proto::{
  ChannelsGetRequest, ChannelsGetResponse, GroupsCreateRequest, GroupsCreateResponse,
  GroupsListRequest, GroupsListResponse, GroupsRecipientsGetRequest, GroupsRecipientsGetResponse,
  MessagesGetRequest, MessagesGetResponse, SearchMessageRequest, SearchMessageResponse,
  SearchMessageResponseData, SearchUsernamesRequest, SearchUsernamesResponse,
  ServerMembersGetRequest, ServerMembersGetResponse, ServersCreateRequest, ServersCreateResponse,
  UsersCreateRequest, UsersCreateResponse, UsersEmailConfirmationRequest,
  UsersEmailConfirmationResponse, UsersForgotPasswordRequest, UsersForgotPasswordResponse,
  UsersLoginRequest, UsersLoginResponse, UsersResetPasswordRequest, UsersResetPasswordResponse,
  chaty_service_server::ChatyService, search_message_response,
};
use tonic::{Request, Response, Status};

use crate::controller::{
  ApiController,
  channels::channels_get::channels_get,
  groups::{
    groups_create::groups_create, groups_list::groups_list,
    groups_recipients_get::groups_recipients_get,
  },
  messages::messages_get::messages_get,
  search::search_usernames::search_usernames,
  servers::{server_members_get::server_members_get, servers_create::servers_create},
  users::{
    users_create::users_create, users_email_confirmation::users_email_confirmation,
    users_forgot_password::users_forgot_password, users_login::users_login,
    users_reset_password::users_reset_password,
  },
};

#[tonic::async_trait]
impl ChatyService for ApiController {
  async fn users_create(
    &self,
    request: Request<UsersCreateRequest>,
  ) -> Result<Response<UsersCreateResponse>, Status> {
    users_create(self, request).await
  }

  async fn users_login(
    &self,
    request: Request<UsersLoginRequest>,
  ) -> Result<Response<UsersLoginResponse>, Status> {
    users_login(self, request).await
  }

  async fn users_email_confirmation(
    &self,
    request: Request<UsersEmailConfirmationRequest>,
  ) -> Result<Response<UsersEmailConfirmationResponse>, Status> {
    users_email_confirmation(self, request).await
  }

  async fn users_forgot_password(
    &self,
    request: Request<UsersForgotPasswordRequest>,
  ) -> Result<Response<UsersForgotPasswordResponse>, Status> {
    users_forgot_password(self, request).await
  }

  async fn users_reset_password(
    &self,
    request: Request<UsersResetPasswordRequest>,
  ) -> Result<Response<UsersResetPasswordResponse>, Status> {
    users_reset_password(self, request).await
  }

  async fn channels_get(
    &self,
    request: Request<ChannelsGetRequest>,
  ) -> Result<Response<ChannelsGetResponse>, Status> {
    channels_get(self, request).await
  }
  async fn groups_create(
    &self,
    request: Request<GroupsCreateRequest>,
  ) -> Result<Response<GroupsCreateResponse>, Status> {
    groups_create(self, request).await
  }
  async fn groups_list(
    &self,
    request: Request<GroupsListRequest>,
  ) -> Result<Response<GroupsListResponse>, Status> {
    groups_list(self, request).await
  }

  async fn groups_recipients_get(
    &self,
    request: Request<GroupsRecipientsGetRequest>,
  ) -> Result<Response<GroupsRecipientsGetResponse>, Status> {
    groups_recipients_get(self, request).await
  }

  async fn search_usernames(
    &self,
    request: Request<SearchUsernamesRequest>,
  ) -> Result<Response<SearchUsernamesResponse>, Status> {
    search_usernames(self, request).await
  }

  async fn messages_get(
    &self,
    request: Request<MessagesGetRequest>,
  ) -> Result<Response<MessagesGetResponse>, Status> {
    messages_get(self, request).await
  }

  async fn servers_create(
    &self,
    request: Request<ServersCreateRequest>,
  ) -> Result<Response<ServersCreateResponse>, Status> {
    servers_create(self, request).await
  }

  async fn server_members_get(
    &self,
    request: Request<ServerMembersGetRequest>,
  ) -> Result<Response<ServerMembersGetResponse>, Status> {
    server_members_get(self, request).await
  }

  // TODO: implement rpc
  async fn search_message(
    &self,
    _request: Request<SearchMessageRequest>,
  ) -> Result<Response<SearchMessageResponse>, Status> {
    Ok(Response::new(SearchMessageResponse {
      response: Some(search_message_response::Response::Data(SearchMessageResponseData {
        ..Default::default()
      })),
    }))
  }
}
