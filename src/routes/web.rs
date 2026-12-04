use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::inertia;
use laravel::prelude::*;

use crate::http::handlers::{
    admin, api_docs, api_specification, code_of_conduct, event_accounts, event_calendars, event_rsvps, events, home,
    host, map_events, member_tokens, members, region_map, registration, session, terminal,
};
use crate::http::middleware::{HandleInertiaRequests, require_admin};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/code-of-conduct", code_of_conduct::show);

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
        .middleware(Authenticate)
        .middleware(require_admin)
        .middleware(inertia::middleware(HandleInertiaRequests))
        .group(|route| {
            route.get("/", admin::dashboard::show);
        });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
