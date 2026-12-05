//! Confirming a member's email, which writing posts and comments needs. The framework's
//! `MustVerifyEmail` can't read `users.email_verified_at` as the PHP app's New York wall-clock
//! time, so the notice, the resend, and the signed link are these three handlers.

use laravel::mail::{self, Address};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::ToSpan;
use sha2::{Digest, Sha256};

use crate::http::handlers::home;
use crate::mail::VerifyEmail;
use crate::models::{LocalDateTime, User};

/// How long a verification link works.
const LINK_MINUTES: i64 = 60;

/// The notice: "check your inbox", with a button that sends a new link.
pub async fn create(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Response> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(home::show, ()).into_response());
    }

    Ok(view(
        "auth.verify-email",
        data! {
            title => "verify your email · 518.codes",
            email => user.email,
            status => session.get::<String>("status"),
        },
    )
    .into_response())
}

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(home::show, ()));
    }

    send_link(&user).await?;

    Ok(Redirect::back().with("status", "We sent a new link to your email."))
}

/// The link in the email. It works only for the member it was sent to, at the address it was sent
/// to, and only within [`LINK_MINUTES`]; the route checks the signature.
pub async fn show(
    Authenticated(mut user): Authenticated<User>,
    Params((id, hash)): Params<(u64, String)>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(id == user.id && hash == email_hash(&user.email), 403)?;

    if !user.has_verified_email() {
        update!(user {
            email_verified_at: Some(LocalDateTime::now())
        })
        .await?;
    }

    Ok(Redirect::intended(home::show, ()).with("status", "Your email is verified. Welcome aboard!"))
}

/// Queues an email with a signed link that verifies the member's current address.
pub async fn send_link(user: &User) -> laravel::Result<()> {
    if user.has_verified_email() {
        return Ok(());
    }

    let url = laravel::url::temporary_signed_route(show, LINK_MINUTES.minutes(), (user.id, email_hash(&user.email)))?;
    let email = VerifyEmail {
        name: user.name.clone(),
        url,
        minutes: LINK_MINUTES,
    };
    mail::to(Address::new(&user.email).with_name(&user.name))
        .queue(email)
        .await?;

    Ok(())
}

/// Ties a link to the address it was sent to, so a link to an old address stops working.
fn email_hash(email: &str) -> String {
    hex::encode(Sha256::digest(email.to_lowercase().as_bytes()))
}
