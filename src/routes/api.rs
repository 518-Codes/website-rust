use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::guards::SanctumTokens;
use crate::http::handlers::api::v1::{event_rsvps, events, me, members, my_rsvps, registrations, tokens};

/// The PHP app's `routes/api.php`. Like its `api` rate limiter, each client gets 60 requests a
/// minute: by user on routes that need a token, by IP elsewhere. Logging in and registering are
/// also limited to 10 a minute per IP (`api-auth`). The token guard runs before the throttle, as
/// Laravel's middleware priority orders them, so a rejected token neither counts nor reports a
/// quota.
pub fn routes(route: &mut Router) {
    route.prefix("/v1").group(|route| {
        route
            .middleware(api_limit())
            .middleware(Throttle::per_minute(1_000_000).bucket("api-auth"))
            .group(|route| {
                route.post("/register", registrations::store);
                route.post("/login", tokens::store);
            });

        route.middleware(api_limit()).group(|route| {
            route.get("/events", events::index);
            route.get("/events/{slug}", events::show);
            route.get("/members", members::index);
            route.get("/members/{username}", members::show);
        });

        route
            .middleware(Authenticate::via::<SanctumTokens>())
            .middleware(api_limit())
            .group(|route| {
                route.post("/logout", tokens::destroy);
                route.get("/me", me::show);
                route.patch("/me", me::update);
                route.get("/me/rsvps", my_rsvps::index);
                route.post("/events/{slug}/rsvp", event_rsvps::store);
                route.delete("/events/{slug}/rsvp", event_rsvps::destroy);
            });
    });

    route.fallback(async |request: Request| -> laravel::Result<()> {
        let path = request.path().trim_start_matches('/');
        Err(laravel::abort_with(
            404,
            format!("The route {path} could not be found."),
        ))
    });
}

fn api_limit() -> Throttle {
    Throttle::per_minute(1_000_000).bucket("api")
}
