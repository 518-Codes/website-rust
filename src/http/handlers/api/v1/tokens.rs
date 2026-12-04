//! `POST /api/v1/login` issues an API token for an email and password, and `POST /api/v1/logout`
//! revokes the token the request sent.

use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::php_json::PhpJson;
use crate::http::resources;
use crate::models::{PersonalAccessToken, User};

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: String,
    #[validate(required, max_length(255))]
    device_name: String,
}

pub async fn store(Valid(input): Valid<Login>) -> laravel::Result<PhpJson> {
    let user = match User::first_where(User::email.eq(&input.email)).await? {
        Some(user) if laravel::hash::check(&input.password, &user.password).await => user,
        _ => invalid!(email => "These credentials do not match our records."),
    };
    let token = PersonalAccessToken::issue(&user, &input.device_name).await?;

    let avatar_url = user.avatar_url().await?;

    Ok(PhpJson(
        json!({ "token": token, "user": resources::me(&user, avatar_url, false) }),
    ))
}

/// The guard already found the token, so the bearer value names one.
pub async fn destroy(request: Request) -> laravel::Result<NoContent> {
    let bearer = request.bearer_token().unwrap_or_default();
    if let Some(token) = PersonalAccessToken::find_by_bearer(bearer).await? {
        token.delete().await?;
    }

    Ok(NoContent)
}
