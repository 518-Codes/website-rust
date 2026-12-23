use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{LimitBody, LimitUploads, PreventRequestForgery, Throttle, ValidateSignature};
use laravel::inertia;
use laravel::prelude::*;
use laravel::rate_limit::Limit;

use crate::http::handlers::admin::{
    album_covers, albums, comments as admin_comments, dashboard, meetups, photo_moves, photo_publications,
    photo_uploads, photos, posts as admin_posts, reports as admin_reports, rsvps, session as admin_session,
    ski_trip as admin_ski_trip, skills, tags, users,
};
use crate::http::handlers::{
    api_docs, api_specification, code_of_conduct, email_verifications, event_accounts, event_calendars, event_rsvps,
    events, gallery, home, host, map_events, member_tokens, members, post_comments, post_feeds, post_image_uploads,
    post_images, post_previews, post_publications, post_reactions, posts, region_map, registration, reports, session,
    ski_trip, ski_trip_signups, storage_files, terminal,
};
use crate::http::middleware::{
    HandleInertiaRequests, authenticate_admin, redirect_to_panel, require_admin, require_verified_email,
};
use crate::models::SkiTrip;

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/code-of-conduct", code_of_conduct::show);
    route.get("/storage/{*path}", storage_files::show);
    route
        .put("/storage/{*path}", storage_files::update)
        .middleware(LimitBody::megabytes(12))
        .middleware(ValidateSignature)
        .without_middleware::<PreventRequestForgery>();

    // The region map and its events, and the API docs, which the PHP app served as web routes.
    route.get("/map", region_map::show);
    route.get("/api/map-events", map_events::index);
    route.get("/api/docs", api_docs::show);
    route.get("/api/docs.json", api_specification::show);

    route.get("/gallery", gallery::index);
    route.get("/gallery/{gallery_album:slug}", gallery::show);

    // Before `/events/{slug}`, so a meetup published with the trip's slug lists it on /events...
    route.get(SkiTrip::PATH, ski_trip::show);
    // A room of people signing up shares its Wi-Fi's address, so the limit is roomy...
    route
        .post(&format!("{}/signups", SkiTrip::PATH), ski_trip_signups::store)
        .middleware(
            Throttle::per_minute(20)
                .and(Limit::per_hour(100))
                .bucket("ski-trip-signups"),
        );
    route.redirect("/ski", SkiTrip::PATH);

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

    forum(route);

    // Only the admin panel and the post editor render with Inertia, so public pages keep their
    // HTML error views.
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

/// Posts: reading is public; writing needs a verified email, and every write has its own limit.
fn forum(route: &mut Router) {
    route.get("/posts", posts::index);
    route.get("/posts/feed.xml", post_feeds::show);
    route.get("/posts/{post:slug}", posts::show);

    route.middleware(Authenticate).group(|route| {
        route.get("/verify-email", email_verifications::create);
        route
            .post("/verify-email", email_verifications::store)
            .middleware(Throttle::per_minute(6).bucket("verification-resend"));
        route
            .get("/verify-email/{id}/{hash}", email_verifications::show)
            .middleware(ValidateSignature)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));

        route
            .post("/reports", reports::store)
            .middleware(Throttle::per_hour(20).bucket("reports"));

        route.middleware(require_verified_email).group(|route| {
            route
                .post("/posts", posts::store)
                .middleware(Throttle::per_hour(5).and(Limit::per_day(10)).bucket("posts"));
            route
                .put("/posts/{post}", posts::update)
                .middleware(Throttle::per_minute(30).bucket("post-saves"));
            route.delete("/posts/{post}", posts::destroy);
            route
                .post("/posts/{post}/publication", post_publications::store)
                .middleware(Throttle::per_hour(5).bucket("post-publications"));
            route.delete("/posts/{post}/publication", post_publications::destroy);
            route
                .post("/posts/previews", post_previews::store)
                .middleware(Throttle::per_minute(60).bucket("post-previews"));
            route
                .post("/posts/image-uploads", post_image_uploads::store)
                .middleware(Throttle::per_hour(60).bucket("post-image-uploads"));
            route
                .post("/posts/images", post_images::store)
                .middleware(Throttle::per_hour(60).bucket("post-images"));

            route
                .post("/posts/{post:slug}/comments", post_comments::store)
                .middleware(Throttle::per_minute(5).and(Limit::per_hour(40)).bucket("comments"));
            route
                .put("/comments/{post_comment}", post_comments::update)
                .middleware(Throttle::per_minute(30).bucket("comment-edits"));
            route.delete("/comments/{post_comment}", post_comments::destroy);

            route
                .post("/posts/{post:slug}/reactions", post_reactions::store)
                .middleware(Throttle::per_minute(60).bucket("reactions"));
            route
                .delete("/posts/{post:slug}/reactions", post_reactions::destroy)
                .middleware(Throttle::per_minute(60).bucket("reactions"));
        });
    });

    route
        .middleware(inertia::middleware(HandleInertiaRequests))
        .middleware(Authenticate)
        .middleware(require_verified_email)
        .group(|route| {
            route.get("/posts/new", posts::create);
            route.get("/posts/{post}/edit", posts::edit);
        });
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

    route.get("/photos", photos::index);
    route.get("/photos/create", photos::create);
    route
        .post("/photos/uploads", photo_uploads::store)
        .middleware(Throttle::per_minute(10).bucket("photo-uploads"));
    route.post("/photos", photos::store);
    route.delete("/photos", photos::selected::destroy);
    route.get("/photos/{gallery_photo}/edit", photos::edit);
    route.put("/photos/{gallery_photo}", photos::update);
    route.delete("/photos/{gallery_photo}", photos::destroy);
    route.post("/photos/{gallery_photo}/moves", photo_moves::store);
    route.post("/photos/{gallery_photo}/publication", photo_publications::store);
    route.delete("/photos/{gallery_photo}/publication", photo_publications::destroy);

    route.get("/albums", albums::index);
    route.get("/albums/create", albums::create);
    route.post("/albums", albums::store);
    route.get("/albums/{gallery_album}/edit", albums::edit);
    route.put("/albums/{gallery_album}", albums::update);
    route.delete("/albums/{gallery_album}", albums::destroy);
    route.put("/albums/{gallery_album}/cover", album_covers::update);

    route.get("/reports", admin_reports::index);
    route.put("/reports/{report}", admin_reports::update);

    route.get("/posts", admin_posts::index);
    route.put("/posts/{post}", admin_posts::update);
    route.delete("/posts/{post}", admin_posts::destroy);

    route.get("/comments", admin_comments::index);
    route.put("/comments/{post_comment}", admin_comments::update);
    route.delete("/comments/{post_comment}", admin_comments::destroy);

    route.get("/ski-trip", admin_ski_trip::show);
    route.put("/ski-trip", admin_ski_trip::update);
    route.get("/ski-trip/export", admin_ski_trip::exports::show);
    route.delete("/ski-trip/signups", admin_ski_trip::signups::destroy);

    route.get("/users", users::index);
    route.get("/users/{user}/edit", users::edit);
    route.put("/users/{user}", users::update);
}
