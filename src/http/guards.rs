use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{LocalDateTime, PersonalAccessToken, User};

/// Laravel Sanctum's token guard (`auth:sanctum`), for the tokens in `personal_access_tokens` that
/// either app issued. Like Sanctum, it rejects expired tokens and stamps `last_used_at` on every
/// request a token authenticates. No route checks abilities, as in the PHP app.
#[singleton]
pub struct SanctumTokens;

impl RequestGuard for SanctumTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(bearer) = request.bearer_token() else {
            return Ok(None);
        };
        let Some(mut token) = PersonalAccessToken::find_by_bearer(bearer).await? else {
            return Ok(None);
        };
        if token.is_expired() {
            return Ok(None);
        }
        let Some(user) = User::find(token.tokenable_id).await? else {
            return Ok(None);
        };

        update!(token {
            last_used_at: Some(LocalDateTime::now())
        })
        .await?;

        Ok(Some(user))
    }
}
