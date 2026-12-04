//! RSVPing from an event's page: the PHP `EventDetail` component's `rsvp` action.

use laravel::auth::Auth;
use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::events::{self, PENDING_ACCOUNT, PendingAccount, RSVPD};
use crate::models::{LocalDateTime, Rsvp, User};

/// A guest types their name and email; a member RSVPs as themselves.
#[laravel::input]
#[validate(anyone)]
pub struct GuestRsvp {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, email, max_length(255))]
    email: String,
}

/// Saves the RSVP, linked to the member whose email it is. A guest whose email isn't a member's
/// is then offered an account (see `event_accounts`). An email RSVPs once per event.
pub async fn store(
    auth: Auth<User>,
    session: Session,
    Params(slug): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    let meetup = events::published(&slug).first_or_fail().await?;

    let (name, email, member) = match auth.user().await? {
        Some(user) => (user.name.clone(), user.email.clone(), Some(user)),
        None => {
            let form: GuestRsvp = request.validate().await?;
            let member = User::first_where(User::email.eq(&form.email)).await?;
            (form.name, form.email, member)
        }
    };

    let rsvp = create!(Rsvp {
        meetup_id: meetup.id,
        user_id: member.as_ref().map(|user| user.id),
        name: name.clone(),
        email: email.clone(),
        created_at: LocalDateTime::now(),
        updated_at: LocalDateTime::now(),
    })
    .await;
    match rsvp {
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(email => "This email is already registered for this event.");
        }
        rsvp => rsvp?,
    };

    session.flash(RSVPD, meetup.id);
    if member.is_none() {
        session.put(
            PENDING_ACCOUNT,
            PendingAccount {
                meetup_id: meetup.id,
                name,
                email,
            },
        );
    }

    Ok(Redirect::to(format!("/events/{}", meetup.slug)))
}
