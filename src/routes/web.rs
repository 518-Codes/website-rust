use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::inertia;
use laravel::prelude::*;

use crate::http::handlers::{admin, code_of_conduct, home, session};
use crate::http::middleware::{HandleInertiaRequests, require_admin};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/code-of-conduct", code_of_conduct::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", session::create);
        route.post("/login", session::store);
    });
    route.post("/logout", session::destroy).middleware(Authenticate);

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
