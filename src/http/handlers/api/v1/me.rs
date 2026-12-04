//! `GET` and `PATCH /api/v1/me`: the token's member, with their email and notification settings.

use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::Sometimes;

use super::members::load_profile;
use crate::http::php_json::PhpJson;
use crate::http::resources;
use crate::models::User;

/// Any subset of the profile fields. Fields the request leaves out keep their values.
#[laravel::input(fills = User)]
#[validate(authenticated)]
pub struct UpdateProfile {
    #[validate(required, max_length(255))]
    name: Sometimes<String>,
    #[validate(max_length(255))]
    headline: Sometimes<Option<String>>,
    #[validate(max_length(2000))]
    bio: Sometimes<Option<String>>,
    #[validate(max_length(255))]
    company: Sometimes<Option<String>>,
    #[validate(url, max_length(255))]
    website_url: Sometimes<Option<String>>,
    #[validate(url, max_length(255))]
    github_url: Sometimes<Option<String>>,
    #[validate(url, max_length(255))]
    twitter_url: Sometimes<Option<String>>,
    #[validate(url, max_length(255))]
    linkedin_url: Sometimes<Option<String>>,
}

pub async fn show(Authenticated(mut user): Authenticated<User>) -> laravel::Result<PhpJson> {
    load_profile(&mut user).await?;

    let avatar_url = user.avatar_url().await?;

    Ok(PhpJson(resources::wrap(resources::me(&user, avatar_url, true))))
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(input): Valid<UpdateProfile>,
) -> laravel::Result<PhpJson> {
    update!(user { ..input }).await?;
    load_profile(&mut user).await?;

    let avatar_url = user.avatar_url().await?;

    Ok(PhpJson(resources::wrap(resources::me(&user, avatar_url, true))))
}
