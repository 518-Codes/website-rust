//! Saving a guest's RSVP as an account, offered on the event page right after they RSVP: the PHP
//! `EventDetail` component's `createAccount` and `skipAccountCreation` actions.

use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::ValidationError;

use crate::http::handlers::events::{self, PENDING_ACCOUNT, PendingAccount, RSVPD};
use crate::models::{LocalDateTime, Rsvp, User};

#[laravel::input]
#[validate(anyone)]
pub struct CreateAccount {
    /// The PHP rule is `nullable|string|min:8`, so a blank password still creates the account.
    #[serde(rename = "newPassword")]
    #[validate(min_length(8), label = "new password")]
    new_password: Option<Password>,
}

/// Creates a member with the RSVP's name and email, logs them in, and links their RSVP to them.
pub async fn store(
    auth: Auth<User>,
    session: Session,
    Params(slug): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    let meetup = events::published(&slug).first_or_fail().await?;
    let page = Redirect::to(format!("/events/{}", meetup.slug));
    let Some(pending) = session
        .get::<PendingAccount>(PENDING_ACCOUNT)
        .filter(|pending| pending.meetup_id == meetup.id)
    else {
        return Ok(page);
    };

    let form = match request.validate::<CreateAccount>().await {
        Ok(form) => form,
        Err(ValidationError::Invalid(errors)) => {
            session.flash(RSVPD, meetup.id);
            return Ok(page.with_errors(errors));
        }
        Err(ValidationError::Failed(error)) => return Err(error),
    };
    let password = form.new_password.unwrap_or_else(|| Password::from(""));

    let user = create!(User {
        name: pending.name.clone(),
        email: pending.email.clone(),
        username: unique_username(&pending.name).await?,
        password: &password,
        created_at: LocalDateTime::now(),
        updated_at: LocalDateTime::now(),
    })
    .await?;
    auth.login(&user).await?;

    let rsvps = Rsvp::query()
        .filter(Rsvp::meetup_id.eq(meetup.id) & Rsvp::email.eq(&user.email))
        .get()
        .await?;
    for mut rsvp in rsvps {
        update!(rsvp {
            user_id: Some(user.id),
            updated_at: LocalDateTime::now(),
        })
        .await?;
    }

    session.forget(PENDING_ACCOUNT);
    session.flash(RSVPD, meetup.id);

    Ok(page)
}

/// Declines the offer: the RSVP stays a guest's.
pub async fn destroy(session: Session, Params(slug): Params<String>) -> laravel::Result<Redirect> {
    let meetup = events::published(&slug).first_or_fail().await?;

    session.forget(PENDING_ACCOUNT);
    session.flash(RSVPD, meetup.id);

    Ok(Redirect::to(format!("/events/{}", meetup.slug)))
}

/// The name as a slug, with the first free number appended when a member already has it.
async fn unique_username(name: &str) -> laravel::Result<String> {
    let base = name.ascii().slug();
    let mut username = base.clone();
    let mut suffix = 1;

    while User::query().filter(User::username.eq(&username)).exists().await? {
        username = format!("{base}{suffix}");
        suffix += 1;
    }

    Ok(username)
}
