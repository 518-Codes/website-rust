//! `POST` and `DELETE /api/v1/events/{slug}/rsvp`: the token's member RSVPs to an event, or
//! cancels their RSVP.

use laravel::auth::Authenticated;
use laravel::http::NoContent;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use super::events::{ensure_published, find};
use crate::http::php_json::PhpJson;
use crate::http::resources;
use crate::models::{Meetup, Rsvp, User};

/// RSVPs the member by email, unless that email already has. Responds `201` for a new RSVP and
/// `200` for an existing one, with the event.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
) -> laravel::Result<Response> {
    let mut event = find(&slug).await?;
    ensure_published(&event)?;
    if event.has_ended() {
        invalid!(event => "This event has already ended.");
    }

    let existing = Rsvp::first_where(Rsvp::meetup_id.eq(event.id) & Rsvp::email.eq(&user.email)).await?;
    if existing.is_none() {
        create!(Rsvp {
            meetup_id: event.id,
            email: &user.email,
            name: &user.name,
            user_id: Some(user.id),
        })
        .await?;
    }

    event.load(Meetup::tags).await?;
    event.load_count(Meetup::rsvps).await?;
    let response = PhpJson(resources::wrap(resources::event(&event)));

    Ok(match existing {
        None => response.with_status(StatusCode::CREATED).into_response(),
        Some(_) => response.into_response(),
    })
}

/// Cancels every RSVP to the event with the member's ID or email, or responds `404` if there are
/// none.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
) -> laravel::Result<NoContent> {
    let event = find(&slug).await?;
    ensure_published(&event)?;

    let rsvps = Rsvp::query()
        .filter(Rsvp::meetup_id.eq(event.id) & (Rsvp::user_id.eq(Some(user.id)) | Rsvp::email.eq(&user.email)))
        .get()
        .await?;
    if rsvps.is_empty() {
        return Err(laravel::abort_with(404, ""));
    }
    Rsvp::destroy(rsvps.iter().map(|rsvp| rsvp.id)).await?;

    Ok(NoContent)
}
