//! A member's API tokens, which the PHP editor created and revoked through Livewire actions.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{PersonalAccessToken, User, UserPolicy};

#[laravel::input]
#[validate(authorize(UserPolicy::update, route("user")))]
pub struct NewToken {
    #[validate(required, max_length(255), label = "new token name")]
    name: String,
}

/// Shows the new token on the editor once, as the PHP page did right after creating it.
pub async fn store(member: User, Valid(form): Valid<NewToken>) -> laravel::Result<Redirect> {
    let bearer = PersonalAccessToken::issue(&member, &form.name).await?;

    Ok(Redirect::to(format!(
        "/members/{}/edit",
        member.username.as_deref().unwrap_or_default()
    ))
    .with("plain_text_token", bearer))
}

pub async fn destroy(
    auth: Authenticated<User>,
    member: User,
    Params((_, token_id)): Params<(String, u64)>,
) -> laravel::Result<Redirect> {
    auth.authorize(UserPolicy::update, &member).await?;
    member
        .tokens()
        .filter(PersonalAccessToken::id.eq(token_id))
        .delete()
        .await?;

    Ok(Redirect::to(format!(
        "/members/{}/edit",
        member.username.as_deref().unwrap_or_default()
    )))
}
