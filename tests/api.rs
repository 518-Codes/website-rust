//! The versioned JSON API under `/api/v1`, which existing clients use. Response bodies, status
//! codes, validation errors, and pagination follow the PHP app's `Api\V1` controllers exactly.

use app::models::{LocalDateTime, Meetup, PersonalAccessToken, Rsvp, User};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;
use sha2::{Digest, Sha256};

fn at(offset: laravel::time::Span) -> LocalDateTime {
    laravel::now().checked_add(offset).unwrap().into()
}

fn with_token_prefix() -> Application {
    app::testing::configure()
        .with_env("SANCTUM_TOKEN_PREFIX", "518_")
        .create()
}

#[laravel::test]
async fn events_paginate_with_laravel_links_and_meta(app: Application) -> laravel::Result<()> {
    for days in [3, 1, 2] {
        create!(Meetup::factory() { slug: format!("in-{days}-days"), starts_at: at(days.days()), ends_at: None::<LocalDateTime> })
            .await?;
    }
    create!(Meetup::factory().draft() { starts_at: at(4.days()) }).await?;
    create!(Meetup::factory() { slug: "last-week", starts_at: at(-7.days()), ends_at: None::<LocalDateTime> }).await?;

    let page = app.get("/api/v1/events?per_page=2&page=2").await;
    page.assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.slug", "in-3-days")
        .assert_json_path("meta.current_page", 2)
        .assert_json_path("meta.from", 3)
        .assert_json_path("meta.to", 3)
        .assert_json_path("meta.last_page", 2)
        .assert_json_path("meta.per_page", 2)
        .assert_json_path("meta.total", 3)
        .assert_json_path("links.next", serde_json::Value::Null)
        .assert_json_count_at("meta.links", 4)
        .assert_json_path("meta.links.0.label", "&laquo; Previous");
    let links = page.json()["links"].clone();
    assert!(
        links["first"].as_str().unwrap().ends_with("/api/v1/events?page=1"),
        "{links}"
    );
    assert!(
        links["prev"].as_str().unwrap().ends_with("/api/v1/events?page=1"),
        "{links}"
    );

    app.get("/api/v1/events")
        .await
        .assert_json_path("data.0.slug", "in-1-days")
        .assert_json_path("meta.per_page", 20);
    app.get("/api/v1/events?filter=past&per_page=1000")
        .await
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.slug", "last-week")
        .assert_json_path("meta.per_page", 100);

    Ok(())
}

#[laravel::test]
async fn list_parameters_fail_with_the_php_messages(app: Application) {
    let response = app.get("/api/v1/events?filter=bogus&per_page=0").await;
    response.assert_status(422);
    assert_eq!(
        response.json(),
        json!({
            "message": "The selected filter is invalid. (and 1 more error)",
            "errors": {
                "filter": ["The selected filter is invalid."],
                "per_page": ["The per page field must be at least 1."],
            },
        })
    );

    app.get("/api/v1/events?per_page=05")
        .await
        .assert_status(422)
        .assert_json_path("errors.per_page.0", "The per page field must be an integer.");
    app.get("/api/v1/members?search[]=a")
        .await
        .assert_status(422)
        .assert_json_path("errors.search.0", "The search field must be a string.");
    app.get("/api/v1/me/rsvps?per_page=abc").await.assert_status(401);
}

#[laravel::test]
async fn an_event_shows_plain_text_tags_and_rsvp_count(app: Application) -> laravel::Result<()> {
    let event = create!(Meetup::factory() {
        slug: "build-night",
        description: "<p>Bring a laptop &amp; an idea.</p>",
        what_to_expect: Some("<ul><li>Pizza</li></ul>"),
        starts_at: LocalDateTime("2027-01-14T18:30:00".parse()?),
        ends_at: Some(LocalDateTime("2027-01-14T21:00:00".parse()?)),
    })
    .await?;
    for email in ["a@example.com", "b@example.com"] {
        create!(Rsvp {
            meetup_id: event.id,
            name: "Guest",
            email
        })
        .await?;
    }

    let response = app.get("/api/v1/events/build-night").await;

    response.assert_ok();
    let data = &response.json()["data"];
    assert_eq!(data["description"], "Bring a laptop & an idea.");
    assert_eq!(data["what_to_expect"], "Pizza");
    assert_eq!(data["starts_at"], "2027-01-14T18:30:00-05:00");
    assert_eq!(data["ends_at"], "2027-01-14T21:00:00-05:00");
    assert_eq!(
        data["venue"],
        json!({ "location": event.location, "latitude": 42.6527, "longitude": -73.752 })
    );
    assert_eq!(data["tags"], json!([]));
    assert_eq!(data["rsvp_count"], 2);
    assert_eq!(data["url"], laravel::url::to("/events/build-night"));

    Ok(())
}

#[laravel::test]
async fn unpublished_and_missing_events_are_not_found(app: Application) -> laravel::Result<()> {
    create!(Meetup::factory().draft() { slug: "secret" }).await?;

    let draft = app.get("/api/v1/events/secret").await;
    draft.assert_not_found();
    assert_eq!(draft.text(), "{\n    \"message\": \"\"\n}");

    app.get("/api/v1/events/nope")
        .await
        .assert_not_found()
        .assert_json_path("message", "No query results for model [App\\Models\\Meetup] nope");

    Ok(())
}

#[laravel::test]
async fn members_list_only_members_with_usernames(app: Application) -> laravel::Result<()> {
    create!(User::factory() { name: "Zed Zero", username: "zed" }).await?;
    create!(User::factory() { name: "Ann Able", username: "ann" }).await?;
    create!(User::factory() { name: "No Handle", username: None::<String> }).await?;

    app.get("/api/v1/members")
        .await
        .assert_ok()
        .assert_json_path("meta.total", 2)
        .assert_json_path("data.0.username", "ann")
        .assert_json_missing_path("data.0.email")
        .assert_json_missing_path("data.0.skills");
    app.get("/api/v1/members?search=Zed")
        .await
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.username", "zed");
    app.get("/api/v1/members/ann")
        .await
        .assert_ok()
        .assert_json_path("data.skills", json!([]))
        .assert_json_path("data.links.twitter", serde_json::Value::Null)
        .assert_json_missing_path("data.email");
    app.get("/api/v1/members/nobody")
        .await
        .assert_not_found()
        .assert_json_path("message", "No query results for model [App\\Models\\User] nobody");

    Ok(())
}

#[laravel::test]
async fn tokens_authenticate_like_sanctum(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = PersonalAccessToken::issue(&user, "phone").await?;

    let guest = app.get("/api/v1/me").await;
    guest.assert_unauthorized();
    assert_eq!(guest.text(), r#"{"message":"Unauthenticated."}"#);

    app.travel_to(laravel::now().timestamp());
    app.get("/api/v1/me")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.email", user.email.as_str())
        .assert_json_path("data.notification_preferences.reminder_timing", json!(["24h", "1h"]));
    let stored = PersonalAccessToken::find(token.split('|').next().unwrap().parse::<u64>()?)
        .await?
        .unwrap();
    assert_eq!(stored.last_used_at, Some(LocalDateTime::now()));

    let (id, plain) = token.split_once('|').unwrap();
    for wrong in [
        format!("{id}|{plain}x"),
        format!("9{id}|{plain}"),
        format!("x{id}|{plain}"),
    ] {
        app.get("/api/v1/me").token(wrong).await.assert_unauthorized();
    }
    app.get("/api/v1/me").token(plain).await.assert_ok();

    let mut stored = stored;
    update!(stored {
        expires_at: Some(at(-1.seconds()))
    })
    .await?;
    app.get("/api/v1/me").token(&token).await.assert_unauthorized();

    Ok(())
}

/// `{id}|{prefix}{40 letters and digits}{their CRC32}`, stored as the SHA-256 of the part after
/// the `|`, which is what the PHP app's Sanctum looks up.
#[laravel::test(app = with_token_prefix)]
async fn issued_tokens_use_sanctums_format(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "ada@example.com", password: "secret-password" }).await?;

    let response = app
        .post("/api/v1/login")
        .json(json!({ "email": "ada@example.com", "password": "secret-password", "device_name": "laptop" }))
        .await;

    response.assert_ok().assert_json_path("user.email", "ada@example.com");
    let token = response.json()["token"].as_str().unwrap().to_owned();
    let (id, plain) = token.split_once('|').unwrap();
    let random = plain.strip_prefix("518_").expect("the token starts with the prefix");
    assert_eq!(random.len(), 48);
    let (entropy, checksum) = random.split_at(40);
    assert!(entropy.bytes().all(|byte| byte.is_ascii_alphanumeric()));
    assert_eq!(
        checksum,
        format!(
            "{:08x}",
            crc::Crc::<u32>::new(&crc::CRC_32_ISO_HDLC).checksum(entropy.as_bytes())
        )
    );

    let stored = PersonalAccessToken::find(id.parse::<u64>()?).await?.unwrap();
    assert_eq!(stored.token, hex::encode(Sha256::digest(plain.as_bytes())));
    assert_eq!((stored.tokenable_id, stored.name.as_str()), (user.id, "laptop"));
    assert_eq!(stored.abilities.as_deref(), Some(r#"["*"]"#));
    assert!(stored.expires_at.is_none() && stored.last_used_at.is_none());

    app.post("/api/v1/logout").token(&token).await.assert_no_content();
    assert!(PersonalAccessToken::find(stored.id).await?.is_none());
    app.get("/api/v1/me").token(&token).await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn logging_in_and_registering_fail_with_the_php_errors(app: Application) -> laravel::Result<()> {
    create!(User::factory() { username: "taken", email: "taken@example.com", password: "secret-password" }).await?;

    app.post("/api/v1/login")
        .json(json!({ "email": "taken@example.com", "password": "wrong", "device_name": "cli" }))
        .await
        .assert_status(422)
        .assert_json(json!({
            "message": "These credentials do not match our records.",
            "errors": { "email": ["These credentials do not match our records."] },
        }));

    let response = app
        .post("/api/v1/register")
        .json(json!({
            "username": "taken", "email": "taken@example.com",
            "password": "short", "password_confirmation": "other",
        }))
        .await;
    response.assert_status(422);
    assert_eq!(
        response.json(),
        json!({
            "message": "The name field is required. (and 5 more errors)",
            "errors": {
                "name": ["The name field is required."],
                "username": ["The username has already been taken."],
                "email": ["The email has already been taken."],
                "password": ["The password field must be at least 8 characters.", "The password field confirmation does not match."],
                "device_name": ["The device name field is required."],
            },
        })
    );

    Ok(())
}

#[laravel::test]
async fn registering_creates_a_member_and_a_token(app: Application) -> laravel::Result<()> {
    let response = app
        .post("/api/v1/register")
        .json(json!({
            "name": "New Member", "username": "new-member", "email": "new@example.com",
            "password": "long-enough", "password_confirmation": "long-enough", "device_name": "cli",
        }))
        .await;

    response
        .assert_created()
        .assert_json_path("user.username", "new-member")
        .assert_json_path("user.email", "new@example.com")
        .assert_json_missing_path("user.skills");
    let user = User::first_where(User::email.eq("new@example.com")).await?.unwrap();
    assert!(user.password.as_str().starts_with("$2y$"));
    assert!(user.stored_notification_preferences.is_none());
    let token = response.json()["token"].as_str().unwrap().to_owned();
    app.get("/api/v1/me")
        .token(token)
        .await
        .assert_json_path("data.username", "new-member");

    Ok(())
}

#[laravel::test]
async fn members_update_only_the_fields_they_send(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { headline: "Before", company: "Acme", bio: "Hi" }).await?;
    let token = PersonalAccessToken::issue(&user, "cli").await?;

    app.patch("/api/v1/me")
        .token(&token)
        .json(json!({ "headline": "After", "company": null, "is_admin": true }))
        .await
        .assert_ok()
        .assert_json_path("data.headline", "After")
        .assert_json_path("data.company", serde_json::Value::Null)
        .assert_json_path("data.bio", "Hi");
    let user = User::find(user.id).await?.unwrap();
    assert_eq!(
        (user.headline.as_deref(), user.company.as_deref(), user.is_admin),
        (Some("After"), None, false)
    );

    app.patch("/api/v1/me")
        .token(&token)
        .json(json!({ "name": "", "website_url": "not a url", "bio": "x".repeat(2001) }))
        .await
        .assert_status(422)
        .assert_json(json!({
            "message": "The name field is required. (and 2 more errors)",
            "errors": {
                "name": ["The name field is required."],
                "bio": ["The bio field must not be greater than 2000 characters."],
                "website_url": ["The website url field must be a valid URL."],
            },
        }));

    Ok(())
}

#[laravel::test]
async fn members_rsvp_and_cancel_through_the_api(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = PersonalAccessToken::issue(&user, "cli").await?;
    let event = create!(Meetup::factory() { slug: "upcoming" }).await?;
    let ended =
        create!(Meetup::factory() { slug: "ended", starts_at: at(-5.hours()), ends_at: None::<LocalDateTime> }).await?;
    create!(Meetup::factory().draft() { slug: "draft" }).await?;

    app.post("/api/v1/events/upcoming/rsvp")
        .token(&token)
        .await
        .assert_created()
        .assert_json_path("data.rsvp_count", 1);
    app.post("/api/v1/events/upcoming/rsvp")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.rsvp_count", 1);
    let rsvp = Rsvp::first_where(Rsvp::meetup_id.eq(event.id)).await?.unwrap();
    assert_eq!(
        (rsvp.user_id, rsvp.name.as_str(), rsvp.email.as_str()),
        (Some(user.id), user.name.as_str(), user.email.as_str())
    );

    app.get("/api/v1/me/rsvps")
        .token(&token)
        .await
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.slug", "upcoming");

    app.post("/api/v1/events/ended/rsvp")
        .token(&token)
        .await
        .assert_status(422)
        .assert_json(json!({
            "message": "This event has already ended.",
            "errors": { "event": ["This event has already ended."] },
        }));
    assert!(Rsvp::first_where(Rsvp::meetup_id.eq(ended.id)).await?.is_none());
    app.post("/api/v1/events/draft/rsvp")
        .token(&token)
        .await
        .assert_not_found();

    app.delete("/api/v1/events/upcoming/rsvp")
        .token(&token)
        .await
        .assert_no_content();
    assert!(Rsvp::first_where(Rsvp::meetup_id.eq(event.id)).await?.is_none());
    app.delete("/api/v1/events/upcoming/rsvp")
        .token(&token)
        .await
        .assert_not_found();

    Ok(())
}

/// An RSVP made as a guest with the member's email counts as theirs, as in the PHP app.
#[laravel::test]
async fn guest_rsvps_with_the_members_email_are_theirs(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = PersonalAccessToken::issue(&user, "cli").await?;
    let event = create!(Meetup::factory() { slug: "upcoming" }).await?;
    create!(Rsvp {
        meetup_id: event.id,
        name: "Guest name",
        email: &user.email
    })
    .await?;

    app.get("/api/v1/me/rsvps")
        .token(&token)
        .await
        .assert_json_count_at("data", 1);
    app.post("/api/v1/events/upcoming/rsvp")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.rsvp_count", 1);
    app.delete("/api/v1/events/upcoming/rsvp")
        .token(&token)
        .await
        .assert_no_content();

    Ok(())
}

#[laravel::test]
async fn logging_in_is_limited_to_ten_a_minute_per_ip(app: Application) {
    for _ in 0..10 {
        app.post("/api/v1/login").json(json!({})).await.assert_status(422);
    }

    let limited = app.post("/api/v1/login").json(json!({})).await;
    limited
        .assert_status(429)
        .assert_header("x-ratelimit-limit", "10")
        .assert_header("x-ratelimit-remaining", "0")
        .assert_header_present("retry-after");
    assert_eq!(limited.text(), "{\n    \"message\": \"Too Many Attempts.\"\n}");

    app.post("/api/v1/login")
        .with_ip([203, 0, 113, 7])
        .json(json!({}))
        .await
        .assert_status(422);
    app.get("/api/v1/events").await.assert_ok();
}

#[laravel::test]
async fn the_api_allows_sixty_requests_a_minute_per_user_or_ip(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = PersonalAccessToken::issue(&user, "cli").await?;

    for remaining in (0..60).rev() {
        app.get("/api/v1/members")
            .await
            .assert_ok()
            .assert_header("x-ratelimit-remaining", &remaining.to_string());
    }
    app.get("/api/v1/members").await.assert_status(429);

    app.get("/api/v1/me")
        .token(&token)
        .await
        .assert_ok()
        .assert_header("x-ratelimit-remaining", "59");

    Ok(())
}

#[laravel::test]
async fn unknown_routes_and_methods_answer_as_the_php_app_did(app: Application) {
    let missing = app.get("/api/v1/nope").await;
    missing.assert_not_found();
    assert_eq!(
        missing.text(),
        "{\n    \"message\": \"The route api/v1/nope could not be found.\"\n}"
    );

    let method = app.put("/api/v1/me").await;
    method.assert_status(405).assert_header("allow", "GET, HEAD, PATCH");
    assert_eq!(
        method.text(),
        "{\n    \"message\": \"The PUT method is not supported for route api/v1/me. Supported methods: GET, HEAD, PATCH.\"\n}"
    );
}

#[laravel::test]
async fn the_docs_serve_the_openapi_document(app: Application) {
    let specification = app.get("/api/docs.json").await;
    specification
        .assert_ok()
        .assert_header("content-type", "application/json")
        .assert_json_path("info.title", "518.codes API")
        .assert_json_path("servers.0.url", laravel::url::to("/api/v1"));
    let paths = specification.json()["paths"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(
        paths,
        [
            "/register",
            "/login",
            "/logout",
            "/events",
            "/events/{event}",
            "/events/{event}/rsvp",
            "/members",
            "/members/{member}",
            "/me",
            "/me/rsvps"
        ]
    );

    app.get("/api/docs")
        .await
        .assert_ok()
        .assert_see_html(r#"<meta name="robots" content="noindex, nofollow">"#)
        .assert_see_html("Scalar.createApiReference")
        .assert_see_html(r#"content: {"openapi":"3.1.2","#);
}
