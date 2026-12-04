use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{LimitUploads, PreventRequestForgery};
use laravel::inertia;
use laravel::prelude::*;

use crate::http::handlers::admin::{dashboard, meetups, rsvps, session as admin_session, skills, tags, users};
use crate::http::handlers::{
    api_docs, api_specification, code_of_conduct, event_accounts, event_calendars, event_rsvps, events, home, host,
    map_events, member_tokens, members, region_map, registration, session, storage_files, terminal,
};
use crate::http::middleware::{HandleInertiaRequests, authenticate_admin, redirect_to_panel, require_admin};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/code-of-conduct", code_of_conduct::show);
    route.get("/storage/{*path}", storage_files::show);

    // The region map and its events, and the API docs, which the PHP app served as web routes.
    route.get("/map", region_map::show);
    route.get("/api/map-events", map_events::index);
    route.get("/api/docs", api_docs::show);
    route.get("/api/docs.json", api_specification::show);

    route.get("/events", events::index);
    route.get("/events/{slug}", events::show);
    route.get("/events/{slug}/ics", event_calendars::show);
    route.post("/events/{slug}/rsvp", event_rsvps::store);
    route.post("/events/{slug}/account", event_accounts::store);
    route.delete("/events/{slug}/account", event_accounts::destroy);
    route.get("/host", host::create);
    route.post("/host", host::store);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", session::create);
        route.post("/login", session::store);
        route.get("/register", registration::create);
        route.post("/register", registration::store);
    });
    route.post("/logout", session::destroy).middleware(Authenticate);

    route.post("/terminal", terminal::store);

    route.get("/members", members::index);
    route.get("/members/{user:username}", members::show);
    route.middleware(Authenticate).group(|route| {
        route.get("/members/{user:username}/edit", members::edit);
        route.post("/members/{user:username}", members::update);
        route.post("/members/{user:username}/tokens", member_tokens::store);
        route.post("/members/{user:username}/tokens/{token}/delete", member_tokens::destroy);
    });

    // Only the admin panel renders with Inertia, so public pages keep their HTML error views.
    route
        .prefix("/admin")
        .middleware(inertia::middleware(HandleInertiaRequests))
        .group(|route| {
            route.middleware(redirect_to_panel).group(|route| {
                route.get("/login", admin_session::create);
                route.post("/login", admin_session::store);
            });
            route.post("/logout", admin_session::destroy);

            route
                .middleware(authenticate_admin)
                .middleware(require_admin)
                .group(admin);
        });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}

/// Filament's URLs: `/admin/{resource}`, `/create`, and `/{record}/edit`.
fn admin(route: &mut Router) {
    route.get("/", dashboard::show);

    route.get("/meetups", meetups::index);
    route.get("/meetups/create", meetups::create);
    route
        .post("/meetups", meetups::store)
        .middleware(LimitUploads::megabytes(256));
    route.delete("/meetups", meetups::selected::destroy);
    route.get("/meetups/{meetup}/edit", meetups::edit);
    route
        .put("/meetups/{meetup}", meetups::update)
        .middleware(LimitUploads::megabytes(256));
    route.delete("/meetups/{meetup}", meetups::destroy);
    route.post("/meetups/{meetup}/duplicates", meetups::duplicates::store);
    route.post("/geocode", meetups::geocodes::store);

    route.get("/rsvps", rsvps::index);
    route.post("/rsvps", rsvps::store);
    route.delete("/rsvps", rsvps::selected::destroy);
    route.delete("/rsvps/{rsvp}", rsvps::destroy);

    route.get("/skills", skills::index);
    route.get("/skills/create", skills::create);
    route.post("/skills", skills::store);
    route.delete("/skills", skills::selected::destroy);
    route.get("/skills/{skill}/edit", skills::edit);
    route.put("/skills/{skill}", skills::update);
    route.delete("/skills/{skill}", skills::destroy);

    route.get("/tags", tags::index);
    route.get("/tags/create", tags::create);
    route.post("/tags", tags::store);
    route.delete("/tags", tags::selected::destroy);
    route.get("/tags/{tag}/edit", tags::edit);
    route.put("/tags/{tag}", tags::update);
    route.delete("/tags/{tag}", tags::destroy);

    route.get("/users", users::index);
    route.get("/users/{user}/edit", users::edit);
    route.put("/users/{user}", users::update);
}
