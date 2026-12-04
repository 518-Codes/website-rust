//! `GET /api/v1/events` and `GET /api/v1/events/{slug}`: published events, public.

use laravel::prelude::*;

use super::listing::Listing;
use crate::http::php_json::PhpJson;
use crate::http::resources;
use crate::models::{Meetup, MeetupStatus};

/// Upcoming events, soonest first, or past events, most recent first, with `filter=past`.
pub async fn index(request: Request) -> laravel::Result<PhpJson> {
    let mut listing = Listing::new(&request);
    let past = listing.is_past();
    let per_page = listing.per_page();
    listing.validate()?;

    let query = Meetup::query()
        .filter(Meetup::is_published())
        .with(Meetup::tags)
        .with_count(Meetup::rsvps);
    let query = if past {
        query.filter(Meetup::is_past()).order_by(Meetup::starts_at.desc())
    } else {
        query.filter(Meetup::is_upcoming()).order_by(Meetup::starts_at)
    };
    let events = query.paginate(per_page).await?;

    Ok(PhpJson(resources::paginated(&events, resources::event)))
}

pub async fn show(Params(slug): Params<String>) -> laravel::Result<PhpJson> {
    let mut event = find(&slug).await?;
    ensure_published(&event)?;

    event.load(Meetup::tags).await?;
    event.load_count(Meetup::rsvps).await?;

    Ok(PhpJson(resources::wrap(resources::event(&event))))
}

/// The event a route's `{slug}` names, or PHP's `404` for a missing route model.
pub async fn find(slug: &str) -> laravel::Result<Meetup> {
    Meetup::first_where(Meetup::slug.eq(slug))
        .await?
        .ok_or_else(|| not_found("Meetup", slug))
}

/// Laravel's `ModelNotFoundException` message for a route model, which API clients receive.
pub fn not_found(model: &str, key: &str) -> laravel::Error {
    laravel::abort_with(404, format!("No query results for model [App\\Models\\{model}] {key}"))
}

/// `abort_unless($event->status === MeetupStatus::Published, 404)`: a `404` with an empty message.
pub fn ensure_published(event: &Meetup) -> laravel::Result<()> {
    if event.status == MeetupStatus::Published {
        Ok(())
    } else {
        Err(laravel::abort_with(404, ""))
    }
}
