//! `POST /api/v1/register`: create a member account and an API token for it.

use laravel::model::create;
use laravel::prelude::*;
use serde_json::json;

use crate::http::php_json::PhpJson;
use crate::http::resources;
use crate::models::{PersonalAccessToken, User};

#[laravel::input]
#[validate(anyone)]
pub struct Register {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(255), alpha_dash, unique(User::username))]
    username: String,
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, min_length(8), confirmed)]
    password: String,
    #[validate(required, max_length(255))]
    device_name: String,
}

pub async fn store(Valid(input): Valid<Register>) -> laravel::Result<Response> {
    let user = create!(User {
        name: &input.name,
        username: &input.username,
        email: &input.email,
        password: &input.password,
    })
    .await?;
    let token = PersonalAccessToken::issue(&user, &input.device_name).await?;

    let body = json!({ "token": token, "user": resources::me(&user, None, false) });
    Ok(PhpJson(body).with_status(StatusCode::CREATED).into_response())
}
