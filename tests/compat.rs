//! Compatibility with a database the PHP app created: its own migrations, seeded by
//! tests/compat/php/CompatSeeder.php. scripts/compat/test.sh restores a fresh copy of that fixture
//! for each engine (PostgreSQL, which production runs, and SQLite, which local dev uses) and runs these tests against it, so they must not
//! depend on each other's writes. Without `COMPAT_DATABASE_URL` they skip, unless
//! `COMPAT_REQUIRED=1`.

use std::collections::{BTreeMap, BTreeSet};

use app::mail::{MeetupAnnouncementEmail, MeetupReminderEmail, RsvpConfirmationEmail};
use app::models::{
    Experience, Image, LocalDateTime, Meetup, MeetupScheduleItem, MeetupStatus, NotificationPreferences,
    PersonalAccessToken, Project, Rsvp, Skill, Tag, User,
};
use laravel::db;
use laravel::mail;
use laravel::model::update;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;
use sha2::{Digest, Sha256};

const ADMIN: (&str, &str) = ("admin@518.codes", "admin-password");
const MEMBER: (&str, &str) = ("grace@518.codes", "member-password");

/// The PHP app's Sanctum tokens for ada and grace, and linus's, which expired.
const ADMIN_TOKEN: &str = "1|compat-admin-token-0000000000000000000000000";
const MEMBER_TOKEN: &str = "2|compat-grace-token-0000000000000000000000000";
const EXPIRED_TOKEN: &str = "3|compat-linus-token-0000000000000000000000000";

/// Pages a logged-in member can open, and the text that shows they're logged in.
const MEMBER_PAGES: &[&str] = &[
    "/",
    "/code-of-conduct",
    "/events",
    "/events/wednesday-happy-hour",
    "/host",
];

/// Every page of the admin panel. Add each admin page here as it's built, so the test proves an
/// admin from the PHP database can open it and a member can't.
const ADMIN_PAGES: &[&str] = &[
    "/admin",
    "/admin/meetups",
    "/admin/meetups/create",
    "/admin/meetups/1/edit",
    "/admin/rsvps",
    "/admin/skills",
    "/admin/skills/create",
    "/admin/skills/1/edit",
    "/admin/tags",
    "/admin/tags/create",
    "/admin/tags/1/edit",
    "/admin/users",
    "/admin/users/2/edit",
    "/admin/reports",
    "/admin/posts",
    "/admin/comments",
    "/admin/photos",
    "/admin/photos/create",
    "/admin/albums",
    "/admin/albums/create",
    "/admin/ski-trip",
];

/// Rust migrations with no PHP counterpart. Each only creates `rust_*` tables.
const ADDITIVE_MIGRATIONS: &[&str] = &[
    "2026_12_04_000000_create_rust_sessions_table",
    "2026_12_04_000001_create_rust_cache_tables",
    "2026_12_04_000002_create_rust_queue_tables",
    "2026_12_05_000000_create_rust_posts_tables",
    "2026_12_05_000001_create_rust_gallery_tables",
    "2026_12_05_000002_create_rust_pending_uploads_table",
    "2026_12_23_000000_create_rust_ski_trip_tables",
];

fn compat_app() -> Application {
    app::testing::compat().create()
}

/// An application on its own copy of the fixture, for tests that write through HTTP requests:
/// a request can't join a test's transaction, and the other tests count these tables.
fn compat_write_app() -> Application {
    let url = std::env::var("COMPAT_WRITE_DATABASE_URL").unwrap_or_default();
    app::testing::compat().with_env("DATABASE_URL", url).create()
}

/// An application on a third copy of the fixture, for the tests that send notifications. Their
/// writes must commit, because model events and queued mail wait for the transaction.
fn compat_notify_app() -> Application {
    let url = std::env::var("COMPAT_NOTIFICATIONS_DATABASE_URL").unwrap_or_default();
    app::testing::compat().with_env("DATABASE_URL", url).create()
}

/// A higher bcrypt cost than the PHP app's 12, so logging in rehashes.
fn compat_app_with_cost_13() -> Application {
    app::testing::compat().with_env("BCRYPT_ROUNDS", "13").create()
}

fn has_fixture() -> bool {
    if std::env::var("COMPAT_DATABASE_URL").is_ok_and(|url| !url.is_empty()) {
        return true;
    }
    assert!(
        std::env::var_os("COMPAT_REQUIRED").is_none(),
        "COMPAT_REQUIRED is set but COMPAT_DATABASE_URL isn't; run scripts/compat/test.sh"
    );
    eprintln!("skipped: run scripts/compat/test.sh to test against the PHP app's database");
    false
}

#[laravel::test(app = compat_app)]
async fn migrate_leaves_the_php_schema_and_data_alone(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    migrate_once(&app).await
}

/// The first test that needs the Rust app's tables runs the migration, with every check above;
/// the others wait for it. Without this the admin pages test could migrate before the migrate test
/// took its snapshot of the PHP-only database.
async fn migrate_once(app: &Application) -> laravel::Result<()> {
    static MIGRATED: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();
    MIGRATED.get_or_try_init(|| check_migrate(app)).await?;
    Ok(())
}

async fn check_migrate(app: &Application) -> laravel::Result<()> {
    let schema = php_schema().await?;
    let counts = row_counts().await?;
    let ran_by_php = ran().await?;

    let rust_migrations = migration_files();
    let php_names: BTreeSet<_> = ran_by_php.keys().cloned().collect();
    let mirrored: BTreeSet<_> = rust_migrations
        .iter()
        .filter(|name| !ADDITIVE_MIGRATIONS.contains(&name.as_str()))
        .cloned()
        .collect();
    assert_eq!(
        mirrored, php_names,
        "every PHP migration needs a Rust migration of the same name"
    );

    app.command("migrate --force").await.assert_successful();

    let ran_now = ran().await?;
    for (name, batch) in &ran_by_php {
        assert_eq!(ran_now.get(name), Some(batch), "migrate re-recorded `{name}`");
    }
    let new: BTreeSet<_> = ran_now
        .keys()
        .filter(|name| !ran_by_php.contains_key(*name))
        .cloned()
        .collect();
    let additive: BTreeSet<_> = ADDITIVE_MIGRATIONS.iter().map(|name| name.to_string()).collect();
    assert_eq!(
        new, additive,
        "migrate ran something other than the additive migrations"
    );

    assert_eq!(
        php_schema().await?,
        schema,
        "migrate changed a table the PHP app created"
    );
    assert_eq!(row_counts().await?, counts, "migrate changed the PHP app's rows");

    app.command("migrate --force").await.assert_successful();
    assert_eq!(ran().await?, ran_now, "a second migrate ran something");

    Ok(())
}

#[laravel::test(app = compat_app)]
async fn members_log_in_with_their_php_password_hashes(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let grace = user(MEMBER.0).await?;
    let php_hash = grace.password.as_str().to_owned();
    assert!(
        php_hash.starts_with("$2y$12$"),
        "the fixture's hashes come from PHP's bcrypt"
    );

    app.post("/login")
        .form([("email", MEMBER.0), ("password", "not-her-password")])
        .await
        .assert_redirect()
        .assert_guest();

    let login = app
        .post("/login")
        .form([("email", MEMBER.0), ("password", MEMBER.1)])
        .await;
    login.assert_redirect_to("/").assert_authenticated_as(&grace);

    for page in MEMBER_PAGES {
        app.get(page)
            .with_cookies_from(&login)
            .await
            .assert_ok()
            .assert_see("/members/grace")
            .assert_see("LOGOUT");
    }

    let logout = app.post("/logout").with_cookies_from(&login).await;
    logout.assert_redirect_to("/").assert_guest();

    assert_eq!(
        user(MEMBER.0).await?.password.as_str(),
        php_hash,
        "at the PHP app's cost of 12, logging in keeps the PHP hash"
    );

    Ok(())
}

#[laravel::test(app = compat_app)]
async fn remember_me_reuses_the_php_remember_token(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let php_token = user(ADMIN.0)
        .await?
        .remember_token
        .expect("the fixture's admin has a remember token");

    let login = app
        .post("/login")
        .form([("email", ADMIN.0), ("password", ADMIN.1), ("remember", "1")])
        .await;
    login.assert_redirect_to("/").assert_authenticated();
    let remember = login
        .cookie("remember_web")
        .expect("a remembered login sets the remember cookie");

    assert_eq!(
        user(ADMIN.0).await?.remember_token,
        Some(php_token),
        "remembering a user keeps the token already in users.remember_token"
    );

    // Only the remember cookie, as after the session expires.
    app.get("/admin").cookie("remember_web", &remember).await.assert_ok();

    Ok(())
}

#[laravel::test(app = compat_app)]
async fn only_admins_open_the_admin_panel(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let admin = app
        .post("/login")
        .form([("email", ADMIN.0), ("password", ADMIN.1)])
        .await;
    let member = app
        .post("/login")
        .form([("email", MEMBER.0), ("password", MEMBER.1)])
        .await;
    // The posts and reports screens read the forum's tables, which only the Rust app creates...
    migrate_once(&app).await?;

    for page in ADMIN_PAGES {
        app.get(page).with_cookies_from(&admin).await.assert_ok();
        app.get(page).with_cookies_from(&member).await.assert_forbidden();
        app.get(page).await.assert_redirect_to("/admin/login");
    }

    Ok(())
}

/// A raised bcrypt cost rehashes the PHP hash on login. scripts/compat/test.sh then checks with
/// PHP's own `password_verify` that the PHP app still accepts the new hash.
#[laravel::test(app = compat_app_with_cost_13)]
async fn a_rehash_writes_a_hash_php_reads(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let email = "unverified@518.codes";
    assert!(user(email).await?.password.as_str().starts_with("$2y$12$"));

    app.post("/login")
        .form([("email", email), ("password", MEMBER.1)])
        .await
        .assert_authenticated();

    let rehashed = user(email).await?.password;
    assert!(
        rehashed.as_str().starts_with("$2y$13$"),
        "the rehash keeps PHP's $2y$ prefix"
    );
    assert!(laravel::hash::check(MEMBER.1, &rehashed).await);

    Ok(())
}

/// Every model decodes the PHP app's rows, and its times are Capital Region wall-clock times.
#[laravel::test(app = compat_app)]
async fn the_models_read_the_php_rows(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let (fixture_now, instant) = fixture_clock()?;
    assert_eq!(
        fixture_now.timestamp(),
        instant,
        "LocalDateTime reads wall-clock time in America/New_York"
    );
    app.travel_to(instant);

    let users = User::query()
        .with((User::skills, User::experiences, User::projects))
        .get()
        .await?;
    assert_eq!(users.len(), 7);
    let grace = users
        .iter()
        .find(|user| user.username.as_deref() == Some("grace"))
        .unwrap();
    assert!(!grace.is_admin);
    assert_eq!(
        grace.created_at, fixture_now,
        "PHP wrote created_at as New York wall-clock time"
    );
    assert_eq!(grace.skills.len(), 3);
    assert!(!grace.experiences.is_empty() && !grace.projects.is_empty());
    let preferences = grace.notification_preferences();
    assert!(!preferences.rsvp_confirmation && preferences.announcements);
    assert_eq!(preferences.reminder_timing, ["24h"]);
    let dennis = users
        .iter()
        .find(|user| user.username.as_deref() == Some("dennis"))
        .unwrap();
    assert_eq!(dennis.stored_notification_preferences, None);
    assert!(dennis.notification_preferences().reminders_enabled);
    let ada = users
        .iter()
        .find(|user| user.username.as_deref() == Some("ada"))
        .unwrap();
    assert!(ada.is_admin && ada.email_verified_at.is_some());
    let una = users
        .iter()
        .find(|user| user.username.as_deref() == Some("una"))
        .unwrap();
    assert!(una.email_verified_at.is_none());

    let meetups = Meetup::query()
        .with((Meetup::tags, Meetup::rsvps, Meetup::schedule_items, Meetup::images))
        .get()
        .await?;
    assert_eq!(meetups.len(), 15);
    let by_status = |status| meetups.iter().filter(|meetup| meetup.status == status).count();
    assert_eq!(
        [MeetupStatus::Published, MeetupStatus::Draft, MeetupStatus::Cancelled].map(by_status),
        [11, 2, 2]
    );
    let live = meetups
        .iter()
        .find(|meetup| meetup.slug == "live-monthly-build-night")
        .unwrap();
    assert!(
        live.is_in_progress(),
        "a timezone mistake would end this meetup hours early"
    );
    assert_eq!(live.schedule_items.len(), 4);
    assert_eq!(live.images.len(), 2);
    let happy_hour = meetups
        .iter()
        .find(|meetup| meetup.slug == "wednesday-happy-hour")
        .unwrap();
    assert_eq!(happy_hour.latitude_f64(), Some(42.6527));
    assert!(!happy_hour.has_ended() && !happy_hour.tags.is_empty() && !happy_hour.rsvps.is_empty());
    let no_end = meetups
        .iter()
        .find(|meetup| meetup.slug == "summer-rooftop-meetup")
        .unwrap();
    assert!(no_end.ends_at.is_none() && no_end.has_ended());

    let upcoming = Meetup::query()
        .filter(Meetup::is_published() & Meetup::is_upcoming())
        .count()
        .await?;
    let past = Meetup::query()
        .filter(Meetup::is_published() & Meetup::is_past())
        .count()
        .await?;
    assert_eq!(
        (upcoming, past),
        (7, 4),
        "six future meetups and the live one are upcoming"
    );

    let rsvps = Rsvp::all().await?;
    assert!(rsvps.iter().any(|rsvp| rsvp.user_id.is_some()) && rsvps.iter().any(|rsvp| rsvp.user_id.is_none()));
    assert!(rsvps.iter().any(|rsvp| rsvp.reminder_24h_sent_at.is_some()));
    assert_eq!(Skill::all().await?.len(), 12);
    assert_eq!(Tag::all().await?.len(), 8);
    assert!(!Experience::all().await?.is_empty() && !Project::all().await?.is_empty());
    assert_eq!(MeetupScheduleItem::all().await?.len(), 6 * 4);
    assert!(Image::all().await?.iter().all(|image| image.imageable_id > 0));

    let token = PersonalAccessToken::find_by_bearer("1|compat-admin-token-0000000000000000000000000")
        .await?
        .expect("Sanctum tokens from the PHP app resolve");
    assert_eq!(token.tokenable_id, ada.id);
    assert!(!token.is_expired());
    assert!(PersonalAccessToken::find_by_bearer("1|wrong").await?.is_none());
    let expired = PersonalAccessToken::find_by_bearer("3|compat-linus-token-0000000000000000000000000").await?;
    assert!(expired.is_some_and(|token| token.is_expired()));

    Ok(())
}

/// The models write the PHP app's formats: New York wall-clock timestamps, the enum strings,
/// NUMERIC coordinates, and `json` (not `jsonb`) notification preferences.
#[laravel::test(app = compat_app)]
async fn the_models_write_values_the_php_app_reads(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let (_, instant) = fixture_clock()?;
    app.travel_to(instant);

    // The other tests run alongside this one on the same database and count these rows, so the
    // writes stay in a transaction that rolls back.
    let _email = MEMBER.0;
    let mut transaction = db::begin().await?;
    let rows = transaction
        .scope(async |_| {
            let mut grace = user(MEMBER.0).await?;
            let preferences = NotificationPreferences {
                rsvp_confirmation: true,
                announcements: false,
                reminders_enabled: true,
                reminder_timing: vec!["24h".into(), "1h".into()],
            };
            update!(grace {
                stored_notification_preferences: Some(preferences)
            })
            .await?;
            let mut meetup = Meetup::first_where(Meetup::slug.eq("wednesday-happy-hour"))
                .await?
                .unwrap();
            update!(meetup {
                status: MeetupStatus::Cancelled,
                latitude: Some("42.1234567".parse::<Decimal>()?),
                longitude: Some("-73.7654321".parse::<Decimal>()?),
            })
            .await?;

            db::query!(
                "SELECT CAST(u.notification_preferences AS TEXT) AS preferences, CAST(u.updated_at AS TEXT) AS updated_at,
                    m.status, CAST(m.latitude AS TEXT) AS latitude, CAST(m.longitude AS TEXT) AS longitude
                FROM users u, meetups m WHERE u.id = {grace.id} AND m.id = {meetup.id}"
            )
            .select()
            .await
        })
        .await?;
    transaction.rollback().await?;
    let row = &rows[0];
    let stored: serde_json::Value = serde_json::from_str(&row.try_get::<String>("preferences")?)?;
    assert_eq!(
        stored,
        serde_json::json!({
            "rsvp_confirmation": true, "announcements": false,
            "reminders_enabled": true, "reminder_timing": ["24h", "1h"],
        })
    );
    // Laravel stamps `updated_at` with a UTC `Timestamp`. PostgreSQL connections run in New York
    // time (src/config/database.rs), so it lands as the PHP app's wall-clock time. SQLite, which
    // only local development uses, has no session time zone and keeps Laravel's UTC text.
    let stamped = row.try_get::<String>("updated_at")?;
    if std::env::var("COMPAT_DATABASE_URL").unwrap().starts_with("sqlite:") {
        assert_eq!(stamped, instant.to_string().replace('Z', "+00:00"));
    } else {
        assert_eq!(
            stamped,
            std::env::var("COMPAT_FIXTURE_NOW").unwrap(),
            "PHP reads updated_at as New York time"
        );
    }
    assert_eq!(row.try_get::<String>("status")?, "cancelled");
    assert_eq!(row.try_get::<String>("latitude")?, "42.1234567");
    assert_eq!(row.try_get::<String>("longitude")?, "-73.7654321");

    Ok(())
}

/// The v1 API accepts the tokens the PHP app's Sanctum issued, honors their expiry, stamps
/// `last_used_at` as PHP does, and serves the PHP app's rows.
#[laravel::test(app = compat_app)]
async fn the_api_accepts_php_tokens_and_serves_php_rows(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let (fixture_now, instant) = fixture_clock()?;
    app.travel_to(instant);
    let grace = user(MEMBER.0).await?;

    app.get("/api/v1/me")
        .token(ADMIN_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("data.username", "ada")
        .assert_json_path("data.email", ADMIN.0);
    app.get("/api/v1/me")
        .token(MEMBER_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("data.username", "grace")
        .assert_json_path("data.notification_preferences.rsvp_confirmation", false)
        .assert_json_path("data.notification_preferences.reminder_timing", json!(["24h"]));
    let used = PersonalAccessToken::find_by_bearer(MEMBER_TOKEN).await?.unwrap();
    assert_eq!(
        used.last_used_at,
        Some(fixture_now),
        "PHP reads last_used_at as New York time"
    );
    app.get("/api/v1/me").token(EXPIRED_TOKEN).await.assert_unauthorized();

    let rsvps = app.get("/api/v1/me/rsvps").token(MEMBER_TOKEN).await;
    rsvps.assert_ok();
    assert!(rsvps.json()["meta"]["total"].as_u64().unwrap() > 0);

    app.get("/api/v1/events")
        .await
        .assert_ok()
        .assert_json_path("meta.total", 7)
        .assert_json_path("data.0.slug", "live-monthly-build-night");
    app.get("/api/v1/events?filter=past")
        .await
        .assert_json_path("meta.total", 4);
    let live = Meetup::first_where(Meetup::slug.eq("live-monthly-build-night"))
        .await?
        .unwrap();
    let rsvp_count = Rsvp::query().filter(Rsvp::meetup_id.eq(live.id)).count().await?;
    app.get("/api/v1/events/live-monthly-build-night")
        .await
        .assert_ok()
        .assert_json_path("data.rsvp_count", rsvp_count)
        .assert_json_path("data.starts_at", live.starts_at.iso8601());

    let members = User::query().filter(User::username.is_not_null()).count().await?;
    app.get("/api/v1/members").await.assert_json_path("meta.total", members);
    app.get("/api/v1/members/grace")
        .await
        .assert_ok()
        .assert_json_path("data.name", grace.name.as_str())
        .assert_json_count_at("data.skills", 3);

    let map = app.get("/api/map-events").await;
    map.assert_ok();
    let plotted = map.json();
    assert_eq!(plotted[0]["slug"], "live-monthly-build-night", "{plotted}");
    assert!(plotted.as_array().unwrap().iter().all(|event| event["lat"].is_number()));

    Ok(())
}

/// A token the Rust app issues is the row the PHP app's Sanctum looks up: its morph class, the
/// SHA-256 of the plain text, and every ability.
#[laravel::test(app = compat_app)]
async fn issued_tokens_are_rows_php_sanctum_reads(_app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let grace = user(MEMBER.0).await?;

    // Other tests count the PHP tables' rows, so the token rolls back.
    let mut transaction = db::begin().await?;
    let (bearer, rows) = transaction
        .scope(async |_| {
            let bearer = PersonalAccessToken::issue(&grace, "rust").await?;
            let id: u64 = bearer.split_once('|').unwrap().0.parse()?;
            let rows = db::query!(
                "SELECT tokenable_type, CAST(tokenable_id AS TEXT) AS tokenable_id, token, CAST(abilities AS TEXT) AS abilities
                FROM personal_access_tokens WHERE id = {id}"
            )
            .select()
            .await?;
            laravel::Result::Ok((bearer, rows))
        })
        .await?;
    transaction.rollback().await?;

    let row = &rows[0];
    let plain = bearer.split_once('|').unwrap().1;
    assert_eq!(row.try_get::<String>("tokenable_type")?, r"App\Models\User");
    assert_eq!(row.try_get::<String>("tokenable_id")?, grace.id.to_string());
    assert_eq!(
        row.try_get::<String>("token")?,
        hex::encode(Sha256::digest(plain.as_bytes()))
    );
    assert_eq!(row.try_get::<String>("abilities")?, r#"["*"]"#);

    Ok(())
}

/// The public events pages render the PHP app's meetups: the published ones, in the right list,
/// with their photos, and nothing for drafts or cancelled meetups.
#[laravel::test(app = compat_app)]
async fn the_events_pages_show_the_php_meetups(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let (_, instant) = fixture_clock()?;
    app.travel_to(instant);

    app.get("/")
        .await
        .assert_ok()
        .assert_see("HAPPENING NOW")
        .assert_see_in_order(&["Live: Monthly Build Night", "on the calendar", "Wednesday Happy Hour"])
        .assert_dont_see("Autumn Happy Hour")
        .assert_dont_see("Draft: ");
    app.get("/events")
        .await
        .assert_ok()
        .assert_see("7 events · 6 cities")
        .assert_see_in_order(&[
            "Live: Monthly Build Night",
            "Capital Region Hack Day",
            "--past",
            "Autumn Happy Hour",
            "Summer Rooftop Meetup",
        ])
        .assert_dont_see("Draft: ")
        .assert_dont_see("Cancelled: ");

    let meetups = Meetup::query().with(Meetup::images).get().await?;
    for meetup in &meetups {
        let page = app.get(format!("/events/{}", meetup.slug)).await;
        let calendar = app.get(format!("/events/{}/ics", meetup.slug)).await;
        if meetup.status != MeetupStatus::Published {
            page.assert_not_found();
            calendar.assert_not_found();
            continue;
        }
        page.assert_ok().assert_see(&meetup.title);
        calendar.assert_ok().assert_see(&format!("UID:{}@518.codes", meetup.id));
        for image in meetup.images.iter() {
            page.assert_see_html(&format!(r#"src="/storage/{}""#, image.path));
        }
    }
    app.get("/events/wednesday-happy-hour")
        .await
        .assert_ok()
        .assert_see_html(r#"<a href="/members/grace""#)
        // The PHP page keeps the organizer's contact email private.
        .assert_dont_see("hello@518.codes");

    Ok(())
}

/// The members pages read the PHP app's rows: the directory, search, a profile with its skills,
/// experiences (newest first), projects, and the published meetups the member RSVPed to.
#[laravel::test(app = compat_app)]
async fn the_members_pages_read_the_php_rows(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let users = User::all().await?;
    let directory = app.get("/members").await;
    directory.assert_ok();
    for user in &users {
        directory.assert_see(&user.name);
        directory.assert_see(&format!("/members/{}", user.username.as_deref().unwrap()));
    }

    let grace = user(MEMBER.0).await?;
    let first_name = grace.name.split(' ').next().unwrap().to_lowercase();
    let searched = app.get(format!("/members?search={first_name}")).await;
    searched.assert_ok().assert_see(&grace.name);
    for other in users
        .iter()
        .filter(|other| !other.name.to_lowercase().contains(&first_name))
    {
        searched.assert_dont_see(&format!("/members/{}\"", other.username.as_deref().unwrap()));
    }

    let mut grace = grace;
    grace.load((User::skills, User::experiences, User::projects)).await?;
    let profile = app.get("/members/grace").await;
    profile.assert_ok();
    for skill in &grace.skills {
        profile.assert_see(&skill.name);
    }
    for project in &grace.projects {
        profile.assert_see(&project.title);
    }
    let mut experiences = grace.experiences.clone();
    experiences.sort_by_key(|experience| std::cmp::Reverse(experience.start_year));
    let titles: Vec<&str> = experiences.iter().map(|experience| experience.title.as_str()).collect();
    profile.assert_see_in_order(&titles);

    let rsvps = grace.rsvps().get().await?;
    let mut attended = 0;
    for rsvp in &rsvps {
        let meetup = Meetup::find_or_fail(rsvp.meetup_id).await?;
        if meetup.status == MeetupStatus::Published {
            attended += 1;
            profile.assert_see(&meetup.title);
        } else {
            profile.assert_dont_see(&format!("/events/{}\"", meetup.slug));
        }
    }
    profile.assert_see(&format!("events attended ({attended})"));

    let login = app
        .post("/login")
        .form([("email", MEMBER.0), ("password", MEMBER.1)])
        .await;
    app.get("/members/grace/edit")
        .with_cookies_from(&login)
        .await
        .assert_ok();
    app.get("/members/ada/edit")
        .with_cookies_from(&login)
        .await
        .assert_forbidden();
    app.get("/members/ada/edit").await.assert_redirect_to("/login");

    // A member who never saved preferences (NULL) sees the PHP defaults checked.
    let dennis = app
        .post("/login")
        .form([("email", "dennis@518.codes"), ("password", MEMBER.1)])
        .await;
    let edit = app.get("/members/dennis/edit").with_cookies_from(&dennis).await;
    edit.assert_ok();
    let html = edit.text();
    for name in ["pref_rsvp_confirmation", "pref_announcements", "pref_reminders_enabled"] {
        let tag = html
            .split(&format!("name=\"{name}\""))
            .nth(1)
            .unwrap()
            .split('>')
            .next()
            .unwrap();
        assert!(tag.contains("checked"), "{name} defaults to on");
    }
    assert!(html.contains("value=\"24h\" checked") && html.contains("value=\"1h\" checked"));

    Ok(())
}

/// RSVPs, accounts, and proposals written from the events pages, as the PHP app reads them.
#[laravel::test(app = compat_write_app)]
async fn the_events_pages_write_rows_the_php_app_reads(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let (fixture_now, instant) = fixture_clock()?;
    app.travel_to(instant);
    let grace = user(MEMBER.0).await?;
    let email = MEMBER.0;

    // Grace already RSVP'd to the happy hour, but not to the hack day.
    app.post("/events/wednesday-happy-hour/rsvp")
        .from("/events/wednesday-happy-hour")
        .form([("name", "Grace Again"), ("email", MEMBER.0)])
        .await
        .assert_invalid_messages(&[("email", "This email is already registered for this event.")]);
    app.post("/events/capital-region-hack-day/rsvp")
        .form([("name", "Grace Hopper"), ("email", MEMBER.0)])
        .await
        .assert_redirect_to("/events/capital-region-hack-day");

    let guest = app
        .post("/events/capital-region-hack-day/rsvp")
        .form([("name", "Ada Lovelace"), ("email", "lovelace@example.com")])
        .await;
    app.post("/events/capital-region-hack-day/account")
        .with_cookies_from(&guest)
        .form([("newPassword", "analytical-engine")])
        .await
        .assert_authenticated();

    app.post("/host")
        .form([
            ("title", "Albany Rust Night"),
            ("location", "Troy Public Library, 100 2nd St, Troy, NY"),
            ("proposed_date", "2027-01-15T18:30"),
            ("description", "Rust and systems programming."),
            ("contact_email", "organiser@example.com"),
        ])
        .await
        .assert_redirect_to("/host");

    let rows = db::query!(
        "SELECT r.email, r.user_id, CAST(r.created_at AS TEXT) AS created_at,
            u.username, u.password, CAST(u.notification_preferences AS TEXT) AS preferences
        FROM rsvps r JOIN meetups m ON m.id = r.meetup_id LEFT JOIN users u ON u.id = r.user_id
        WHERE m.slug = 'capital-region-hack-day' AND r.email IN ({email}, 'lovelace@example.com')
        ORDER BY r.email"
    )
    .select()
    .await?;
    let proposals = db::query!(
        "SELECT status, slug, CAST(starts_at AS TEXT) AS starts_at, CAST(ends_at AS TEXT) AS ends_at,
            contact_email, what_to_expect
        FROM meetups WHERE title = 'Albany Rust Night'"
    )
    .select()
    .await?;

    let [grace_rsvp, lovelace] = &rows[..] else {
        panic!("expected two RSVPs, got {}", rows.len());
    };
    assert_eq!(
        grace_rsvp.try_get::<i64>("user_id")?,
        grace.id as i64,
        "an RSVP links to the member by email"
    );
    // As in the test above, only PostgreSQL connections stamp `created_at` in New York time.
    if !std::env::var("COMPAT_DATABASE_URL").unwrap().starts_with("sqlite:") {
        assert_eq!(
            grace_rsvp.try_get::<String>("created_at")?,
            fixture_now.to_string(),
            "New York wall-clock time"
        );
    }
    assert_eq!(lovelace.try_get::<String>("username")?, "ada-lovelace");
    let hash = lovelace.try_get::<String>("password")?;
    assert!(hash.starts_with("$2y$12$"), "PHP's bcrypt cost and prefix");
    assert_eq!(
        lovelace.try_get::<Option<String>>("preferences")?,
        None,
        "the PHP app's defaults apply"
    );

    let [proposal] = &proposals[..] else {
        panic!("expected one proposal, got {}", proposals.len());
    };
    assert_eq!(proposal.try_get::<String>("status")?, "draft");
    assert!(proposal.try_get::<String>("slug")?.starts_with("albany-rust-night-"));
    assert_eq!(
        proposal.try_get::<String>("starts_at")?,
        "2027-01-15 18:30:00",
        "the wall-clock time typed"
    );
    assert_eq!(proposal.try_get::<Option<String>>("ends_at")?, None);
    assert_eq!(proposal.try_get::<Option<String>>("what_to_expect")?, None);
    assert_eq!(proposal.try_get::<String>("contact_email")?, "organiser@example.com");

    Ok(())
}

/// Everything the members code and the terminal write lands in the PHP app's shapes. Requests run
/// outside a test transaction, so the test writes only rows of its own (a member it registers and
/// what hangs off them), and deletes them at the end.
#[laravel::test(app = compat_write_app)]
async fn the_members_code_writes_what_php_reads(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    // The profile editor saves the comment-email preference in a `rust_*` table, which the deploy's
    // `migrate` creates before the Rust app serves a request.
    app.command("migrate --force").await.assert_successful();

    // Registering keeps the email's case and writes a $2y$ cost-12 hash.
    let registered = app
        .post("/register")
        .form([
            ("name", "New Person"),
            ("username", "newperson"),
            ("email", "New.Person@518.codes"),
            ("password", "password123"),
            ("password_confirmation", "password123"),
        ])
        .await;
    registered
        .assert_redirect_to("/members/newperson/edit")
        .assert_authenticated();
    let member = user("New.Person@518.codes").await?;
    assert!(member.password.as_str().starts_with("$2y$12$"));
    assert!(!member.is_admin && member.email_verified_at.is_none());
    app.post("/login")
        .form([("email", "new.person@518.codes"), ("password", "password123")])
        .await
        .assert_guest();
    app.post("/login")
        .form([("email", "New.Person@518.codes"), ("password", "password123")])
        .await
        .assert_authenticated();

    // Saving the editor: basics, preferences, a skill typed by name, experiences, and a project.
    app.post("/members/newperson")
        .with_cookies_from(&registered)
        .form([
            ("headline", "Compat headline"),
            ("github_url", "https://github.com/newperson-518"),
            ("pref_announcements", "on"),
            ("pref_reminders_enabled", "on"),
            ("pref_reminder_timing[]", "1h"),
            ("new_skills[]", "Compat Skill"),
            ("experiences[0][title]", "First job"),
            ("experiences[0][start_year]", "2016"),
            ("experiences[0][end_year]", "2018"),
            ("experiences[1][title]", "Second job"),
            ("experiences[1][start_year]", "2019"),
            ("projects[0][title]", "Side project"),
        ])
        .await
        .assert_redirect_to("/members/newperson");

    let rows = db::query!(
        "SELECT CAST(notification_preferences AS TEXT) AS preferences, headline FROM users WHERE id = {member.id}"
    )
    .select()
    .await?;
    let stored: serde_json::Value = serde_json::from_str(&rows[0].try_get::<String>("preferences")?)?;
    assert_eq!(
        stored,
        serde_json::json!({
            "rsvp_confirmation": false, "announcements": true,
            "reminders_enabled": true, "reminder_timing": ["1h"],
        }),
        "the PHP cast's JSON shape"
    );
    assert_eq!(rows[0].try_get::<String>("headline")?, "Compat headline");
    assert_eq!(member.skills().get().await?[0].slug, "compat-skill");
    let experiences = member.experiences().get().await?;
    assert_eq!(experiences.len(), 2);
    assert_eq!(member.projects().get().await?.len(), 1);

    // Saving again keeps the listed experience and deletes the one the form dropped.
    let first = experiences
        .iter()
        .find(|experience| experience.title == "First job")
        .unwrap();
    app.post("/members/newperson")
        .with_cookies_from(&registered)
        .form([
            ("experiences[0][id]", first.id.to_string().as_str()),
            ("experiences[0][title]", "Renamed job"),
            ("experiences[0][start_year]", "2016"),
        ])
        .await
        .assert_redirect_to("/members/newperson");
    let experiences = member.experiences().get().await?;
    assert_eq!(
        (experiences.len(), experiences[0].id, experiences[0].title.as_str()),
        (1, first.id, "Renamed job")
    );
    assert!(member.projects().get().await?.is_empty());

    // An API token the PHP app's Sanctum resolves: `{id}|{plain}` with the SHA-256 stored.
    let bearer = PersonalAccessToken::issue(&member, "compat").await?;
    let found = PersonalAccessToken::find_by_bearer(&bearer)
        .await?
        .expect("the issued bearer resolves");
    assert_eq!(found.tokenable_id, member.id);
    assert_eq!(found.abilities.as_deref(), Some(r#"["*"]"#));

    // An avatar path keeps resolving, on the public disk's URL when the default disk has none.
    let mut avatar = user("New.Person@518.codes").await?;
    update!(avatar {
        avatar_path: Some("avatars/compat.png".to_owned())
    })
    .await?;
    app.get("/members").await.assert_see("/storage/avatars/compat.png");

    // The terminal registers with the same hash cost, and its RSVP links an email to its member.
    let progress = serde_json::json!({ "step": "register-password", "name": "Term Inal", "username": "terminal", "email": "term@518.codes" });
    app.post("/terminal")
        .json(serde_json::json!({ "input": "password123", "progress": progress }))
        .await
        .assert_authenticated();
    assert!(user("term@518.codes").await?.password.as_str().starts_with("$2y$12$"));

    let meetup = Meetup::first_where(Meetup::slug.eq("wednesday-happy-hour"))
        .await?
        .unwrap();
    let progress = serde_json::json!({ "step": "rsvp-email", "slug": meetup.slug, "name": "Guest" });
    for expected in ["You're going to", "already registered"] {
        let reply = app
            .post("/terminal")
            .json(serde_json::json!({ "input": "New.Person@518.codes", "progress": progress }))
            .await;
        let lines = reply.json()["lines"].to_string();
        assert!(lines.contains(expected), "{lines}");
    }
    let rsvp = Rsvp::first_where(Rsvp::email.eq("New.Person@518.codes") & Rsvp::meetup_id.eq(meetup.id)).await?;
    assert_eq!(rsvp.and_then(|rsvp| rsvp.user_id), Some(member.id));

    Rsvp::query()
        .filter(Rsvp::email.eq("New.Person@518.codes"))
        .delete()
        .await?;
    PersonalAccessToken::query()
        .filter(PersonalAccessToken::id.eq(found.id))
        .delete()
        .await?;
    User::query()
        .filter(User::username.eq("newperson") | User::username.eq("terminal"))
        .delete()
        .await?;
    Skill::query().filter(Skill::slug.eq("compat-skill")).delete().await?;

    Ok(())
}

/// The fixture's clock, as a wall-clock time and as the instant `date` computed for it in
/// America/New_York, so a timezone mistake in the models can't cancel itself out.
/// The reminder command reads the PHP app's RSVPs and `json` preferences, and writes the
/// `reminder_*_sent_at` columns the way PHP does: New York wall-clock time, with no offset.
#[laravel::test(app = compat_notify_app)]
async fn reminders_follow_the_php_preferences_and_stamp_php_timestamps(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let happy_hour = Meetup::first_where(Meetup::slug.eq("wednesday-happy-hour"))
        .await?
        .unwrap();
    let mail = mail::fake();
    let stamped = async || {
        db::query!(
            "SELECT u.email, CAST(r.reminder_24h_sent_at AS TEXT) AS at_24h, CAST(r.reminder_1h_sent_at AS TEXT) AS at_1h,
                CAST(r.updated_at AS TEXT) AS updated_at
            FROM rsvps r JOIN meetups m ON m.id = r.meetup_id JOIN users u ON u.id = r.user_id
            WHERE m.slug = 'wednesday-happy-hour' ORDER BY u.email"
        )
        .select()
        .await
    };
    let recipients = |timing: &str| -> BTreeSet<String> {
        mail.queued::<MeetupReminderEmail>()
            .iter()
            .filter(|sent| sent.mailable().timing == timing)
            .flat_map(|sent| {
                ["grace", "linus", "dennis", "barbara", "ada", "margaret"]
                    .map(|name| format!("{name}@518.codes"))
                    .into_iter()
                    .filter(|email| sent.has_to(email))
            })
            .collect()
    };
    let emails =
        |names: &[&str]| -> BTreeSet<String> { names.iter().map(|name| format!("{name}@518.codes")).collect() };

    // A day before: grace asked for 24h only, linus turned reminders off, dennis never saved any
    // (PHP's defaults apply, NULL in the table), barbara wants both. Guests aren't reminded.
    let a_day_before = happy_hour.starts_at.zoned().checked_sub(24.hours())?;
    app.travel_to(a_day_before.timestamp());
    app.command("notifications:send-reminders --timing=24h")
        .await
        .assert_successful();
    assert_eq!(recipients("24h"), emails(&["grace", "dennis", "barbara"]));
    mail.assert_queued_where::<MeetupReminderEmail>(|sent| {
        sent.subject() == "Reminder: Wednesday Happy Hour is tomorrow"
    });

    app.command("notifications:send-reminders --timing=24h")
        .await
        .assert_successful();
    assert_eq!(
        mail.queued::<MeetupReminderEmail>().len(),
        3,
        "a second run reminds nobody twice"
    );

    // An hour before: grace left 1h out.
    let an_hour_before = happy_hour.starts_at.zoned().checked_sub(1.hours())?;
    app.travel_to(an_hour_before.timestamp());
    app.command("notifications:send-reminders --timing=1h")
        .await
        .assert_successful();
    assert_eq!(recipients("1h"), emails(&["dennis", "barbara"]));

    let rows = stamped().await?;
    let sent_at: BTreeMap<String, (Option<String>, Option<String>, String)> = rows
        .iter()
        .map(|row| {
            let email = row.try_get::<String>("email")?;
            let times = (
                row.try_get("at_24h")?,
                row.try_get("at_1h")?,
                row.try_get("updated_at")?,
            );
            Ok((email, times))
        })
        .collect::<laravel::Result<_>>()?;
    let day_before = a_day_before.strftime("%Y-%m-%d %H:%M:%S").to_string();
    let hour_before = an_hour_before.strftime("%Y-%m-%d %H:%M:%S").to_string();
    assert_eq!(day_before, "2026-12-05 18:30:00", "the wall-clock time PHP writes");
    let sent = |name: &str| sent_at[&format!("{name}@518.codes")].clone();
    assert_eq!(sent("grace"), (Some(day_before.clone()), None, day_before.clone()));
    assert_eq!(
        sent("barbara"),
        (Some(day_before.clone()), Some(hour_before.clone()), hour_before.clone())
    );
    assert_eq!(
        sent("dennis"),
        (Some(day_before.clone()), Some(hour_before.clone()), hour_before)
    );
    let linus = sent("linus");
    assert_eq!((linus.0, linus.1), (None, None), "reminders are off for linus");

    Ok(())
}

/// Publishing a draft the PHP app wrote announces it to the members whose stored preferences, or
/// PHP's defaults for a member who never saved any, say yes.
#[laravel::test(app = compat_notify_app)]
async fn publishing_a_php_draft_announces_by_the_php_preferences(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let (_, instant) = fixture_clock()?;
    app.travel_to(instant);
    let mut draft = Meetup::first_where(Meetup::slug.eq("draft-spring-workshop-series"))
        .await?
        .unwrap();
    assert_eq!(draft.status, MeetupStatus::Draft);
    let mail = mail::fake();

    update!(draft {
        status: MeetupStatus::Published
    })
    .await?;

    // Everyone but linus, who turned announcements off. dennis and una have no stored preferences.
    let announced: Vec<_> = mail.queued::<MeetupAnnouncementEmail>();
    assert_eq!(announced.len(), 6);
    for email in [
        "admin@518.codes",
        "grace@518.codes",
        "margaret@518.codes",
        "dennis@518.codes",
        "barbara@518.codes",
        "unverified@518.codes",
    ] {
        assert!(
            announced.iter().any(|sent| sent.has_to(email)),
            "{email} wasn't announced to"
        );
    }
    assert!(!announced.iter().any(|sent| sent.has_to("linus@518.codes")));
    assert_eq!(announced[0].subject(), "New meetup: Draft: Spring Workshop Series");

    Ok(())
}

/// An RSVP's confirmation follows the member's stored `rsvp_confirmation`, and always goes to a
/// guest.
#[laravel::test(app = compat_notify_app)]
async fn rsvp_confirmations_follow_the_php_preferences(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let (_, instant) = fixture_clock()?;
    app.travel_to(instant);
    let mail = mail::fake();
    let page = "/events/capital-region-hack-day";

    // grace turned confirmations off, dennis never saved preferences (the default is on).
    for email in [MEMBER.0, "dennis@518.codes"] {
        let member = user(email).await?;
        app.post(format!("{page}/rsvp"))
            .acting_as(&member)
            .await
            .assert_redirect_to(page);
    }
    app.post(format!("{page}/rsvp"))
        .form([("name", "Katherine Johnson"), ("email", "katherine@example.com")])
        .await
        .assert_redirect_to(page);

    let confirmed = mail.queued::<RsvpConfirmationEmail>();
    assert_eq!(confirmed.len(), 2, "grace opted out");
    assert!(
        confirmed
            .iter()
            .any(|sent| sent.has_to("dennis@518.codes") && sent.mailable().name == "Dennis Ortiz")
    );
    assert!(confirmed.iter().any(|sent| sent.has_to("katherine@example.com")));

    Ok(())
}

fn fixture_clock() -> laravel::Result<(LocalDateTime, laravel::time::Timestamp)> {
    let now = std::env::var("COMPAT_FIXTURE_NOW").expect("scripts/compat/test.sh sets COMPAT_FIXTURE_NOW");
    let epoch: i64 = std::env::var("COMPAT_FIXTURE_EPOCH")
        .expect("scripts/compat/test.sh sets COMPAT_FIXTURE_EPOCH")
        .parse()?;
    Ok((
        LocalDateTime(now.replace(' ', "T").parse()?),
        laravel::time::Timestamp::from_second(epoch)?,
    ))
}

async fn user(email: &str) -> laravel::Result<User> {
    User::first_where(User::email.eq(email))
        .await?
        .ok_or_else(|| laravel::abort(404))
}

/// The `migrations` table: each recorded migration and its batch.
async fn ran() -> laravel::Result<BTreeMap<String, i64>> {
    let rows = db::query!("SELECT migration, batch FROM migrations").select().await?;
    rows.iter()
        .map(|row| Ok((row.try_get("migration")?, row.try_get("batch")?)))
        .collect()
}

fn migration_files() -> BTreeSet<String> {
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/database/migrations");
    std::fs::read_dir(directory)
        .expect("database/migrations exists")
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            name.strip_suffix(".rs").map(str::to_owned)
        })
        .collect()
}

/// Every table the PHP app owns, as its columns, indexes, and foreign keys.
async fn php_schema() -> laravel::Result<BTreeMap<String, Vec<String>>> {
    let connection = db::default_connection()?;
    let mut schema = BTreeMap::new();
    for table in php_tables().await? {
        let mut lines = Vec::new();
        for column in connection.schema().columns(&table).await? {
            lines.push(format!(
                "column {} {} nullable={} default={:?} auto_increment={}",
                column.name, column.type_name, column.nullable, column.default, column.auto_increment
            ));
        }
        let mut indexes: Vec<_> = connection
            .schema()
            .indexes(&table)
            .await?
            .into_iter()
            .map(|index| {
                format!(
                    "index {} {:?} unique={} primary={}",
                    index.name, index.columns, index.unique, index.primary
                )
            })
            .collect();
        indexes.sort();
        lines.extend(indexes);
        let mut foreign_keys: Vec<_> = connection
            .schema()
            .foreign_keys(&table)
            .await?
            .into_iter()
            .map(|key| {
                format!(
                    "foreign {:?} {:?} -> {}{:?} on_update={:?} on_delete={:?}",
                    key.name, key.columns, key.foreign_table, key.foreign_columns, key.on_update, key.on_delete
                )
            })
            .collect();
        foreign_keys.sort();
        lines.extend(foreign_keys);
        schema.insert(table, lines);
    }
    Ok(schema)
}

async fn row_counts() -> laravel::Result<BTreeMap<String, u64>> {
    let connection = db::default_connection()?;
    let mut counts = BTreeMap::new();
    for table in php_tables().await? {
        let count = connection.table(table.as_str()).count().await?;
        counts.insert(table, count);
    }
    Ok(counts)
}

async fn php_tables() -> laravel::Result<Vec<String>> {
    let tables = db::default_connection()?.schema().tables().await?;
    Ok(tables
        .into_iter()
        .map(|table| table.name)
        .filter(|name| !name.starts_with("rust_") && name != "migrations" && !name.starts_with("sqlite_"))
        .collect())
}
