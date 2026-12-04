//! The admin panel at `/admin`, which replaces the PHP app's Filament panel. These port the PHP
//! app's tests/Feature/Filament tests, GeocodingServiceTest, and MeetupGeocodingTest.

use app::models::{Image, LocalDateTime, Meetup, MeetupScheduleItem, MeetupStatus, Rsvp, Skill, Tag, User};
use app::services::geocoding::{self, Coordinates};
use laravel::http::client::{self, Attachment};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::storage;
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    User::factory().admin().create().await
}

fn decimal(value: &str) -> Decimal {
    value.parse().unwrap()
}

fn nominatim(lat: &str, lon: &str) -> client::HttpFake {
    client::fake().with("nominatim.openstreetmap.org/*", json!([{ "lat": lat, "lon": lon }]))
}

/// The create form's fields for a meetup with no relations, as the browser sends them.
fn meetup_form(title: &str, slug: &str) -> Vec<(String, String)> {
    [
        ("title", title),
        ("slug", slug),
        ("description", "<p>A great meetup for PHP developers.</p>"),
        ("location", "1 Washington Ave, Albany, NY"),
        ("starts_at", "2026-06-01T18:00"),
        ("ends_at", "2026-06-01T20:00"),
        ("status", "published"),
    ]
    .map(|(key, value)| (key.to_owned(), value.to_owned()))
    .into()
}

#[laravel::test]
async fn guests_go_to_the_panel_login_and_members_are_forbidden(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.get("/admin/meetups").await.assert_redirect_to("/admin/login");
    app.get("/admin/meetups").acting_as(&member).await.assert_forbidden();
    app.get("/admin/login")
        .acting_as(&admin().await?)
        .await
        .assert_redirect_to("/admin");

    Ok(())
}

#[laravel::test]
async fn only_admins_log_in_to_the_panel(app: Application) -> laravel::Result<()> {
    let member = create!(User::factory() { email: "member@example.com", password: "secret-password" }).await?;
    create!(User::factory().admin() { email: "admin@example.com", password: "secret-password" }).await?;

    app.post("/admin/login")
        .form([("email", member.email.as_str()), ("password", "secret-password")])
        .await
        .assert_invalid_messages(&[("email", "These credentials do not match our records.")])
        .assert_guest();

    // A guest who wanted a page is sent back to it.
    let wanted = app.get("/admin/tags").await;
    app.post("/admin/login")
        .with_cookies_from(&wanted)
        .form([("email", "admin@example.com"), ("password", "secret-password")])
        .await
        .assert_redirect_to("/admin/tags")
        .assert_authenticated();

    Ok(())
}

#[laravel::test]
async fn the_dashboard_shows_the_stats_and_the_drafts(app: Application) -> laravel::Result<()> {
    let published = Meetup::factory().create().await?;
    create!(Rsvp {
        meetup_id: published.id,
        name: "Alice",
        email: "alice@example.com"
    })
    .await?;
    // Drafts submitted in the same second keep Filament's tiebreak, the lower ID first...
    let submitted = LocalDateTime("2026-12-01T09:00:00".parse()?);
    create!(Meetup::factory().draft() {
        title: "Draft: Hack Night",
        contact_email: Some("host@example.com".to_owned()),
        created_at: submitted,
    })
    .await?;
    create!(Meetup::factory().draft() { title: "Draft: Book Club", created_at: submitted }).await?;

    app.get("/admin")
        .acting_as(&admin().await?)
        .await
        .assert_inertia()
        .component("admin/Dashboard")
        .equals(
            "stats",
            json!({ "published": 1, "upcoming": 1, "rsvps": 1, "drafts": 2 }),
        )
        .has_count("drafts.data", 2)
        .equals("drafts.data.0.title", "Draft: Hack Night")
        .equals("drafts.data.0.contact_email", "host@example.com")
        .equals("drafts.data.1.title", "Draft: Book Club");

    Ok(())
}

#[laravel::test]
async fn it_lists_meetups_with_their_rsvp_counts(app: Application) -> laravel::Result<()> {
    let meetups = Meetup::factory().count(5).create().await?;
    for (name, email) in [("Alice", "alice@example.com"), ("Bob", "bob@example.com")] {
        create!(Rsvp {
            meetup_id: meetups[2].id,
            name,
            email
        })
        .await?;
    }

    let page = app
        .get("/admin/meetups?sort=rsvps_count:desc")
        .acting_as(&admin().await?)
        .await
        .assert_inertia();
    page.component("admin/meetups/Index")
        .has_count("meetups.data", 5)
        .equals("meetups.data.0.id", meetups[2].id)
        .equals("meetups.data.0.rsvps_count", 2)
        .equals("meetups.data.0.status", "published");

    Ok(())
}

#[laravel::test]
async fn it_searches_meetups_by_title_and_location(app: Application) -> laravel::Result<()> {
    create!(Meetup::factory() { title: "Albany PHP Night" }).await?;
    create!(Meetup::factory() { title: "Rust Night", location: "Troy Music Hall, Troy, NY" }).await?;
    let admin = admin().await?;

    app.get("/admin/meetups?search=troy")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("meetups.data", 1)
        .equals("meetups.data.0.title", "Rust Night");

    Ok(())
}

#[laravel::test]
async fn it_creates_a_meetup(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let tag = create!(Tag {
        name: "php",
        slug: "php"
    })
    .await?;
    let mut form = meetup_form("Albany PHP Meetup", "albany-php-meetup");
    form.push(("tags[0]".into(), tag.id.to_string()));

    let response = app.post("/admin/meetups").acting_as(&admin().await?).form(form).await;

    let meetup = Meetup::first_where(Meetup::slug.eq("albany-php-meetup"))
        .await?
        .unwrap();
    response.assert_redirect_to(format!("/admin/meetups/{}/edit", meetup.id));
    assert_eq!(meetup.status, MeetupStatus::Published);
    assert_eq!(meetup.starts_at, LocalDateTime("2026-06-01T18:00:00".parse()?));
    assert_eq!(
        meetup.tags().get().await?.iter().map(|tag| tag.id).collect::<Vec<_>>(),
        [tag.id]
    );
    // The blank coordinates were looked up; the fake's empty response matched nothing.
    http.assert_sent_count(1);
    assert_eq!((meetup.latitude, meetup.longitude), (None, None));

    Ok(())
}

#[laravel::test]
async fn create_and_create_another_returns_to_the_form(app: Application) -> laravel::Result<()> {
    let _http = client::fake();
    let mut form = meetup_form("Another", "another");
    form.push(("another".into(), "1".into()));

    app.post("/admin/meetups")
        .acting_as(&admin().await?)
        .form(form)
        .await
        .assert_redirect_to("/admin/meetups/create");

    Ok(())
}

#[laravel::test]
async fn it_requires_title_location_and_starts_at(app: Application) -> laravel::Result<()> {
    app.post("/admin/meetups")
        .acting_as(&admin().await?)
        .form([("title", ""), ("location", ""), ("starts_at", ""), ("status", "draft")])
        .await
        .assert_invalid(&["title", "location", "starts_at"]);

    Ok(())
}

#[laravel::test]
async fn slugs_are_unique(app: Application) -> laravel::Result<()> {
    let taken = create!(Meetup::factory() { slug: "taken" }).await?;
    let admin = admin().await?;

    app.post("/admin/meetups")
        .acting_as(&admin)
        .form(meetup_form("Taken", "taken"))
        .await
        .assert_invalid(&["slug"]);

    // Its own slug is fine on its edit form.
    let _http = client::fake();
    app.put(format!("/admin/meetups/{}", taken.id))
        .acting_as(&admin)
        .form(meetup_form("Taken", "taken"))
        .await
        .assert_valid(&["slug"]);

    Ok(())
}

#[laravel::test]
async fn it_edits_a_meetup_and_its_schedule(app: Application) -> laravel::Result<()> {
    let meetup = Meetup::factory().create().await?;
    let doors = create!(meetup.schedule_items() { time: "6:00 PM", title: "Doors", order: 1u16 }).await?;
    let dropped = create!(meetup.schedule_items() { time: "9:00 PM", title: "Goodbye", order: 2u16 }).await?;
    let mut form = meetup_form("Updated Title", "updated-title");
    form.extend(
        [
            ("latitude", "42.65"),
            ("longitude", "-73.75"),
            ("schedule_items[0][time]", "5:30 PM"),
            ("schedule_items[0][title]", "Setup"),
            ("schedule_items[1][id]", &doors.id.to_string()),
            ("schedule_items[1][time]", "6:00 PM"),
            ("schedule_items[1][title]", "Doors open"),
        ]
        .map(|(key, value)| (key.to_owned(), value.to_owned())),
    );

    app.put(format!("/admin/meetups/{}", meetup.id))
        .acting_as(&admin().await?)
        .form(form)
        .await
        .assert_redirect_to(format!("/admin/meetups/{}/edit", meetup.id));

    let meetup = Meetup::find(meetup.id).await?.unwrap();
    assert_eq!(meetup.title, "Updated Title");
    let items = meetup
        .schedule_items()
        .order_by(MeetupScheduleItem::order)
        .get()
        .await?;
    let items: Vec<_> = items.iter().map(|item| (item.title.as_str(), item.order)).collect();
    assert_eq!(items, [("Setup", 1), ("Doors open", 2)]);
    assert!(MeetupScheduleItem::find(dropped.id).await?.is_none());
    let doors = MeetupScheduleItem::find(doors.id).await?.unwrap();
    assert_eq!(doors.title, "Doors open", "the row kept its id");

    Ok(())
}

#[laravel::test]
async fn it_uploads_and_reorders_gallery_images(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let meetup = Meetup::factory().create().await?;
    let kept = create!(meetup.images() { path: "meetup-images/bar.jpg", alt: Some("The bar".to_owned()), order: 0u32 })
        .await?;
    let mut form = meetup_form("Gallery", "gallery");
    form.extend(
        [
            ("latitude", "42.65"),
            ("longitude", "-73.75"),
            ("images[0][alt]", "New photo"),
            ("images[1][id]", &kept.id.to_string()),
            ("images[1][alt]", "The bar"),
        ]
        .map(|(key, value)| (key.to_owned(), value.to_owned())),
    );

    app.put(format!("/admin/meetups/{}", meetup.id))
        .acting_as(&admin().await?)
        .attach("images[0][file]", Attachment::fake_image("photo.png", 64, 48))
        .form(form)
        .await
        .assert_redirect();

    let images = meetup.images().order_by(Image::order).get().await?;
    assert_eq!(images.len(), 2);
    assert!(images[0].path.starts_with("meetup-images/") && images[0].path.ends_with(".png"));
    assert_eq!((images[0].alt.as_deref(), images[0].order), (Some("New photo"), 0));
    assert_eq!((images[1].id, images[1].order), (kept.id, 1));
    disk.assert_exists(&images[0].path).await;

    Ok(())
}

#[laravel::test]
async fn uploads_must_be_images(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let mut form = meetup_form("Gallery", "gallery");
    form.push(("images[0][alt]".into(), "Not an image".into()));

    app.post("/admin/meetups")
        .acting_as(&admin().await?)
        .attach("images[0][file]", Attachment::fake("notes.pdf", 10))
        .form(form)
        .await
        .assert_invalid(&["images.0.file"]);

    Ok(())
}

#[laravel::test]
async fn it_deletes_a_meetup(app: Application) -> laravel::Result<()> {
    let meetup = Meetup::factory().create().await?;
    let image = create!(meetup.images() { path: "meetup-images/bar.jpg", order: 0u32 }).await?;

    app.delete(format!("/admin/meetups/{}", meetup.id))
        .acting_as(&admin().await?)
        .await
        .assert_redirect_to("/admin/meetups");

    assert!(Meetup::find(meetup.id).await?.is_none());
    assert!(Image::find(image.id).await?.is_none(), "the gallery rows go with it");

    Ok(())
}

#[laravel::test]
async fn it_bulk_deletes_meetups(app: Application) -> laravel::Result<()> {
    let meetups = Meetup::factory().count(3).create().await?;

    app.delete("/admin/meetups")
        .acting_as(&admin().await?)
        .form([
            ("ids[0]", meetups[0].id.to_string()),
            ("ids[1]", meetups[2].id.to_string()),
        ])
        .await
        .assert_redirect();

    let left: Vec<u64> = Meetup::all().await?.iter().map(|meetup| meetup.id).collect();
    assert_eq!(left, [meetups[1].id]);

    Ok(())
}

#[laravel::test]
async fn it_duplicates_a_meetup_to_next_week_as_a_draft(app: Application) -> laravel::Result<()> {
    let tag = create!(Tag {
        name: "happy hour",
        slug: "happy-hour"
    })
    .await?;
    // Crosses the March 14, 2027 DST change: the copy must keep the 6pm wall-clock time.
    let meetup = create!(Meetup::factory() {
        title: "Weekly Happy Hour",
        slug: "weekly-happy-hour",
        location: "The Olde English, Albany",
        starts_at: LocalDateTime("2027-03-11T18:00:00".parse()?),
        ends_at: Some(LocalDateTime("2027-03-11T21:00:00".parse()?)),
    })
    .await?;
    meetup.tags().attach(&[tag.id]).await?;
    create!(meetup.schedule_items() { time: "6:00 PM", title: "Doors", order: 1u16 }).await?;
    create!(meetup.images() { path: "meetup-images/bar.jpg", alt: Some("The bar".to_owned()), order: 0u32 }).await?;
    create!(Rsvp {
        meetup_id: meetup.id,
        name: "Alice",
        email: "alice@example.com"
    })
    .await?;
    let admin = admin().await?;

    let response = app
        .post(format!("/admin/meetups/{}/duplicates", meetup.id))
        .acting_as(&admin)
        .await;

    let copy = Meetup::first_where(Meetup::slug.eq("weekly-happy-hour-2027-03-18"))
        .await?
        .unwrap();
    response.assert_redirect_to(format!("/admin/meetups/{}/edit", copy.id));
    assert_eq!(copy.status, MeetupStatus::Draft);
    assert_eq!(copy.location, "The Olde English, Albany");
    assert_eq!(copy.starts_at, LocalDateTime("2027-03-18T18:00:00".parse()?));
    assert_eq!(copy.ends_at, Some(LocalDateTime("2027-03-18T21:00:00".parse()?)));
    assert_eq!(
        copy.tags().get().await?.iter().map(|tag| tag.id).collect::<Vec<_>>(),
        [tag.id]
    );
    let items = copy.schedule_items().get().await?;
    assert_eq!(
        items.iter().map(|item| item.title.as_str()).collect::<Vec<_>>(),
        ["Doors"]
    );
    let images = copy.images().get().await?;
    assert_eq!(
        images.iter().map(|image| image.path.as_str()).collect::<Vec<_>>(),
        ["meetup-images/bar.jpg"]
    );
    assert_eq!(copy.rsvps().count().await?, 0);
    assert_eq!(Meetup::find(meetup.id).await?.unwrap().status, MeetupStatus::Published);

    // Duplicating the same meetup again gets a distinct slug instead of failing.
    app.post(format!("/admin/meetups/{}/duplicates", meetup.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(
        Meetup::query()
            .filter(Meetup::slug.eq("weekly-happy-hour-2027-03-18-2"))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn the_edit_page_lists_the_meetups_rsvps(app: Application) -> laravel::Result<()> {
    let meetup = Meetup::factory().create().await?;
    let other = Meetup::factory().create().await?;
    create!(Rsvp {
        meetup_id: meetup.id,
        name: "Alice",
        email: "alice@example.com"
    })
    .await?;
    create!(Rsvp {
        meetup_id: meetup.id,
        name: "Bob",
        email: "bob@example.com"
    })
    .await?;
    create!(Rsvp {
        meetup_id: other.id,
        name: "Carol",
        email: "carol@example.com"
    })
    .await?;

    app.get(format!("/admin/meetups/{}/edit?rsvps_sort=name:desc", meetup.id))
        .acting_as(&admin().await?)
        .await
        .assert_inertia()
        .component("admin/meetups/Edit")
        .equals("meetup.slug", meetup.slug.as_str())
        .has_count("rsvps.data", 2)
        .equals("rsvps.data.0.name", "Bob");

    Ok(())
}

#[laravel::test]
async fn it_lists_rsvps_with_their_meetup_titles(app: Application) -> laravel::Result<()> {
    let meetup = create!(Meetup::factory() { title: "Test Meetup" }).await?;
    create!(Rsvp {
        meetup_id: meetup.id,
        name: "Alice",
        email: "alice@example.com"
    })
    .await?;
    create!(Rsvp {
        meetup_id: meetup.id,
        name: "Bob",
        email: "bob@example.com"
    })
    .await?;

    app.get("/admin/rsvps?sort=name:asc")
        .acting_as(&admin().await?)
        .await
        .assert_inertia()
        .component("admin/rsvps/Index")
        .has_count("rsvps.data", 2)
        .equals("rsvps.data.0.meetup", "Test Meetup")
        .equals("rsvps.data.0.name", "Alice");

    Ok(())
}

#[laravel::test]
async fn it_creates_and_deletes_rsvps(app: Application) -> laravel::Result<()> {
    let meetup = Meetup::factory().create().await?;
    let admin = admin().await?;
    let meetup_id = meetup.id.to_string();

    app.post("/admin/rsvps")
        .acting_as(&admin)
        .form([
            ("meetup_id", meetup_id.as_str()),
            ("name", "Alice"),
            ("email", "alice@example.com"),
        ])
        .await
        .assert_redirect_to("/admin/rsvps");
    app.post("/admin/rsvps")
        .acting_as(&admin)
        .form([
            ("meetup_id", meetup_id.as_str()),
            ("name", "Alice"),
            ("email", "alice@example.com"),
        ])
        .await
        .assert_invalid(&["email"]);

    let rsvp = Rsvp::first_where(Rsvp::email.eq("alice@example.com")).await?.unwrap();
    app.delete(format!("/admin/rsvps/{}", rsvp.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(Rsvp::find(rsvp.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn it_lists_skills(app: Application) -> laravel::Result<()> {
    for name in ["Rust", "PHP", "Go"] {
        create!(Skill {
            name,
            slug: name.to_lowercase()
        })
        .await?;
    }

    app.get("/admin/skills?sort=name:asc")
        .acting_as(&admin().await?)
        .await
        .assert_inertia()
        .component("admin/skills/Index")
        .has_count("skills.data", 3)
        .equals("skills.data.0.name", "Go")
        .equals("skills.data.0.users_count", 0);

    Ok(())
}

#[laravel::test]
async fn it_lists_tags(app: Application) -> laravel::Result<()> {
    for name in ["one", "two", "three", "four", "five"] {
        create!(Tag { name, slug: name }).await?;
    }

    app.get("/admin/tags")
        .acting_as(&admin().await?)
        .await
        .assert_inertia()
        .component("admin/tags/Index")
        .has_count("tags.data", 5);

    Ok(())
}

#[laravel::test]
async fn it_creates_edits_and_deletes_a_tag(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.post("/admin/tags")
        .acting_as(&admin)
        .form([("name", ""), ("slug", "")])
        .await
        .assert_invalid(&["name", "slug"]);

    app.post("/admin/tags")
        .acting_as(&admin)
        .form([("name", "Laravel"), ("slug", "laravel")])
        .await
        .assert_redirect();
    let tag = Tag::first_where(Tag::slug.eq("laravel")).await?.unwrap();
    assert_eq!(tag.name, "Laravel");

    app.put(format!("/admin/tags/{}", tag.id))
        .acting_as(&admin)
        .form([("name", "Updated"), ("slug", "updated")])
        .await
        .assert_redirect_to(format!("/admin/tags/{}/edit", tag.id));
    let tag = Tag::find(tag.id).await?.unwrap();
    assert_eq!((tag.name.as_str(), tag.slug.as_str()), ("Updated", "updated"));

    app.delete(format!("/admin/tags/{}", tag.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/tags");
    assert!(Tag::find(tag.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn it_lists_users(app: Application) -> laravel::Result<()> {
    User::factory().count(3).create().await?;

    app.get("/admin/users")
        .acting_as(&admin().await?)
        .await
        .assert_inertia()
        .component("admin/users/Index")
        .has_count("users.data", 4);

    Ok(())
}

#[laravel::test]
async fn the_admin_access_toggle_grants_and_revokes_the_panel(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let admin = admin().await?;
    let url = format!("/admin/users/{}", member.id);

    app.get(format!("{url}/edit"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/users/Edit")
        .equals("user.is_admin", false)
        .missing("user.password");

    app.put(&url)
        .acting_as(&admin)
        .form([
            ("name", member.name.as_str()),
            ("email", member.email.as_str()),
            ("is_admin", "1"),
        ])
        .await
        .assert_redirect_to(format!("{url}/edit"));
    let promoted = User::find(member.id).await?.unwrap();
    assert!(promoted.is_admin);
    assert_eq!(promoted.password, member.password, "the edit leaves the password alone");
    app.get("/admin").acting_as(&promoted).await.assert_ok();

    app.put(&url)
        .acting_as(&admin)
        .form([("name", member.name.as_str()), ("email", member.email.as_str())])
        .await
        .assert_redirect();
    assert!(!User::find(member.id).await?.unwrap().is_admin);

    Ok(())
}

#[laravel::test]
async fn geocoding_returns_the_first_match(_app: Application) {
    let http = nominatim("42.6525793", "-73.7562317");

    let coordinates = geocoding::geocode("Albany, NY").await;

    assert_eq!(
        coordinates,
        Some(Coordinates {
            lat: decimal("42.6525793"),
            lng: decimal("-73.7562317")
        })
    );
    http.assert_sent(|request| {
        request.url().starts_with("https://nominatim.openstreetmap.org/search?")
            && request.url().contains("q=Albany%2C+NY")
            && request.url().contains("format=jsonv2")
            && request.has_header("user-agent", "518codes-map/1.0 (https://518.codes)")
    });
}

#[laravel::test]
async fn geocoding_returns_nothing_when_nothing_matches(_app: Application) {
    let _http = client::fake().with("nominatim.openstreetmap.org/*", json!([]));

    assert_eq!(geocoding::geocode("nowhere at all").await, None);
}

#[laravel::test]
async fn geocoding_returns_nothing_on_a_failed_request(_app: Application) {
    let _http = client::fake().with("nominatim.openstreetmap.org/*", 500);

    assert_eq!(geocoding::geocode("Albany, NY").await, None);
}

#[laravel::test]
async fn a_meetup_is_geocoded_on_create_when_its_coordinates_are_blank(app: Application) -> laravel::Result<()> {
    let _http = nominatim("42.6525793", "-73.7562317");

    app.post("/admin/meetups")
        .acting_as(&admin().await?)
        .form(meetup_form("Geocode Me", "geocode-me"))
        .await
        .assert_redirect();

    let meetup = Meetup::first_where(Meetup::slug.eq("geocode-me")).await?.unwrap();
    assert_eq!(meetup.latitude, Some(decimal("42.6525793")));
    assert_eq!(meetup.longitude, Some(decimal("-73.7562317")));

    Ok(())
}

#[laravel::test]
async fn manually_entered_coordinates_are_kept(app: Application) -> laravel::Result<()> {
    let http = nominatim("1.0", "2.0");
    let mut form = meetup_form("Manual Coords", "manual-coords");
    form.push(("latitude".into(), "40.0".into()));
    form.push(("longitude".into(), "-73.5".into()));

    app.post("/admin/meetups")
        .acting_as(&admin().await?)
        .form(form)
        .await
        .assert_redirect();

    let meetup = Meetup::first_where(Meetup::slug.eq("manual-coords")).await?.unwrap();
    assert_eq!(meetup.latitude, Some(decimal("40.0")));
    assert_eq!(meetup.longitude, Some(decimal("-73.5")));
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_meetup_is_geocoded_on_save_when_its_coordinates_are_cleared(app: Application) -> laravel::Result<()> {
    let _http = nominatim("42.6525793", "-73.7562317");
    let meetup = Meetup::factory().create().await?;

    app.put(format!("/admin/meetups/{}", meetup.id))
        .acting_as(&admin().await?)
        .form(meetup_form("Moved", "moved"))
        .await
        .assert_redirect();

    let meetup = Meetup::find(meetup.id).await?.unwrap();
    assert_eq!(meetup.latitude, Some(decimal("42.6525793")));

    Ok(())
}

#[laravel::test]
async fn the_geocode_action_returns_coordinates(app: Application) -> laravel::Result<()> {
    let _http = nominatim("42.6525793", "-73.7562317");

    app.post("/admin/geocode")
        .acting_as(&admin().await?)
        .json(json!({ "location": "Albany, NY" }))
        .await
        .assert_ok()
        .assert_json(json!({ "lat": "42.6525793", "lng": "-73.7562317" }));

    Ok(())
}
