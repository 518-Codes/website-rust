//! `GET /api/map-events`: the meetups the region map plots, for the home page and `/map`.

use crate::http::php_json::PhpJson;
use crate::http::resources;
use crate::models::Meetup;

/// Published, upcoming meetups with coordinates, soonest first, as a bare array. The browser
/// sizes the markers against its own clock, so the list isn't cut off at any horizon.
pub async fn index() -> laravel::Result<PhpJson> {
    let events = Meetup::query()
        .filter(Meetup::is_published() & Meetup::is_upcoming())
        .filter(Meetup::latitude.is_not_null() & Meetup::longitude.is_not_null())
        .order_by(Meetup::starts_at)
        .get()
        .await?;

    Ok(PhpJson(events.iter().map(resources::map_event).collect()))
}
