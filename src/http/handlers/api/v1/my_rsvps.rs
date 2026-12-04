//! `GET /api/v1/me/rsvps`: the published events the token's member RSVP'd to.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use super::listing::Listing;
use crate::http::php_json::PhpJson;
use crate::http::resources;
use crate::models::{Meetup, Rsvp, User};

/// Events with an RSVP by the member's ID or email, most recent first.
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<PhpJson> {
    let mut listing = Listing::new(&request);
    let per_page = listing.per_page();
    listing.validate()?;

    let events = Meetup::query()
        .filter(Meetup::is_published())
        .has_where(
            Meetup::rsvps,
            Rsvp::user_id.eq(Some(user.id)) | Rsvp::email.eq(&user.email),
        )
        .with(Meetup::tags)
        .with_count(Meetup::rsvps)
        .order_by(Meetup::starts_at.desc())
        .paginate(per_page)
        .await?;

    Ok(PhpJson(resources::paginated(&events, resources::event)))
}
