//! Logging in and out. The PHP site logs members in through its terminal, and its login page only
//! points at it. `store` is the form behind Livewire's `Login` component, which the PHP tests
//! drive; the terminal logs in through its own endpoint (see `terminal.rs`).

use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::home;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create() -> View {
    view("auth.login", data! { title => "login · 518.codes" })
}

/// Checks the password against the PHP app's bcrypt hash, logs the member in, and sends them to
/// the page they wanted, or home. A remembered login also sets the remember cookie.
pub async fn store(auth: Auth<User>, Valid(form): Valid<Login>) -> laravel::Result<Redirect> {
    auth.attempt(&form.email, &form.password)
        .remember(form.remember)
        .await?;

    Ok(Redirect::intended(home::show, ()))
}

pub async fn destroy(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(Redirect::to("/"))
}
