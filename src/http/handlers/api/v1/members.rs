//! `GET /api/v1/members` and `GET /api/v1/members/{username}`: the public member directory.

use laravel::db;
use laravel::prelude::*;

use super::events::not_found;
use super::listing::Listing;
use crate::http::php_json::PhpJson;
use crate::http::resources;
use crate::models::{Experience, User};

/// Members with a username, by name. `search` matches names with SQL `LIKE` as PHP does, so it's
/// case-sensitive on PostgreSQL and `%` and `_` act as wildcards.
pub async fn index(request: Request) -> laravel::Result<PhpJson> {
    let mut listing = Listing::new(&request);
    let search = listing.search();
    let per_page = listing.per_page();
    listing.validate()?;

    let pattern = search.map(|search| format!("%{search}%"));
    let members = User::query()
        .filter(User::username.is_not_null())
        .filter(pattern.map(|pattern| db::raw!("name like {pattern}")))
        .order_by(User::name)
        .paginate(per_page)
        .await?;

    Ok(PhpJson(resources::paginated(&members, |member| {
        resources::member(member, false)
    })))
}

pub async fn show(Params(username): Params<String>) -> laravel::Result<PhpJson> {
    let mut member = User::first_where(User::username.eq(username.as_str()))
        .await?
        .ok_or_else(|| not_found("User", &username))?;
    load_profile(&mut member).await?;

    Ok(PhpJson(resources::wrap(resources::member(&member, true))))
}

/// A member's skills, experiences (newest first), and projects.
pub async fn load_profile(user: &mut User) -> laravel::Result<()> {
    user.load((
        User::skills,
        User::experiences.query(|experiences| experiences.order_by(Experience::start_year.desc())),
        User::projects,
    ))
    .await
}
