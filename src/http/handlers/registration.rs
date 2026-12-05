//! Creating an account. The PHP app's `/register` page only points at the terminal's `register`
//! command, so the form that Livewire's `Register` component validated is this `POST /register`.

use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::model::create;
use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::email_verifications;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Registration {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(255), unique("users", "username"), alpha_dash)]
    username: String,
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, min_length(8), confirmed)]
    password: Password,
}

pub async fn create() -> View {
    view("auth.register", data! { title => "register · 518.codes" })
}

/// Creates the member, logs them in, emails them a verification link, and sends them to their profile to fill it in. The email keeps
/// the case it was typed in, as the PHP app stores it.
pub async fn store(auth: Auth<User>, Valid(form): Valid<Registration>) -> laravel::Result<Redirect> {
    let member = create!(User {
        name: &form.name,
        username: &form.username,
        email: &form.email,
        password: &form.password,
    })
    .await?;

    auth.login(&member).await?;
    email_verifications::send_link(&member).await?;

    Ok(Redirect::to(format!("/members/{}/edit", form.username)))
}
