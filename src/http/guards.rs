use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{ApiKey, User};

#[singleton]
pub struct ApiTokens;

impl RequestGuard for ApiTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(token) = request.bearer_token() else {
            return Ok(None);
        };

        let Some(mut key) = ApiKey::first_where(ApiKey::token_hash.eq(ApiKey::hash(token))).await? else {
            return Ok(None);
        };

        update!(key {
            last_used_at: Some(Timestamp::now())
        })
        .await?;

        User::find(key.user_id).await
    }
}
