//! The events list, an event's page, RSVPing, and the calendar file: the PHP app's
//! EventsIndexTest, EventDetailRsvpTest, EventDetailRsvpAccountTest, IcsDownloadTest, and the
//! event half of MetaTagsTest.

use app::models::{LocalDateTime, Meetup, Rsvp, User};
use laravel::model::create;
use laravel::testing::prelude::*;

fn hours_from_now(hours: i64) -> LocalDateTime {
    laravel::now().checked_add(hours.hours()).unwrap().into()
}

async fn rsvp_for(meetup: &Meetup, email: &str) -> laravel::Result<Rsvp> {
    Rsvp::query()
        .filter(Rsvp::meetup_id.eq(meetup.id) & Rsvp::email.eq(email))
        .first_or_fail()
        .await
}

#[laravel::test]
async fn the_events_index_lists_upcoming_in_progress_and_past_events(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    create!(Meetup::factory() { title: "Future Hack Night" }).await?;
    create!(Meetup::factory() {
        title: "Happening Right Now",
        starts_at: hours_from_now(-1),
        ends_at: Some(hours_from_now(1)),
    })
    .await?;
    create!(Meetup::factory() {
        title: "Archived Meetup",
        starts_at: hours_from_now(-24 * 30),
        ends_at: Some(hours_from_now(-24 * 30 + 2)),
    })
    .await?;
    create!(Meetup::factory() {
        title: "Older Archived Meetup",
        starts_at: hours_from_now(-24 * 90),
        ends_at: Some(hours_from_now(-24 * 90 + 2)),
    })
    .await?;
    Meetup::factory()
        .draft()
        .create()
        .title("Unpublished Past Draft")
        .starts_at(hours_from_now(-24 * 30))
        .await?;

    app.get("/events")
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Happening Right Now",
            "Future Hack Night",
            "events --past",
            "Archived Meetup",
            "Older Archived Meetup",
        ])
        .assert_see("2 events · 1 city")
        .assert_see("happening now")
        .assert_dont_see("ago")
        .assert_dont_see("Unpublished Past Draft");

    Ok(())
}

#[laravel::test]
async fn the_events_index_points_its_calls_to_action_at_the_host_page_and_discord(app: Application) {
    app.get("/events")
        .await
        .assert_ok()
        .assert_see("// no upcoming events")
        .assert_see(&laravel::url::to("/host"))
        .assert_see("https://discord.gg/BRwqYghkgZ")
        .assert_dont_see("One short email on Mondays");
}

#[laravel::test]
async fn an_event_page_shows_a_published_meetup_and_404s_otherwise(app: Application) -> laravel::Result<()> {
    let meetup = create!(Meetup::factory() {
        title: "Intro to Rust",
        description: "<p>Come learn <strong>Rust</strong> with us at the library.</p>",
        what_to_expect: Some("<ul><li>Pizza &amp; drinks</li></ul>".to_owned()),
    })
    .await?;
    let draft = Meetup::factory().draft().create().await?;
    let cancelled = Meetup::factory().cancelled().create().await?;

    app.get(format!("/events/{}", meetup.slug))
        .await
        .assert_ok()
        .assert_see("<title>Intro to Rust · 518.codes</title>")
        .assert_see_html(r#"<meta property="og:title" content="Intro to Rust · 518.codes">"#)
        .assert_see_html(r#"<meta property="og:description" content="Come learn Rust with us at the library.">"#)
        .assert_see_html("<p>Come learn <strong>Rust</strong> with us at the library.</p>")
        .assert_see_html("<ul><li>Pizza &amp; drinks</li></ul>")
        .assert_see("No RSVPs yet. Be the first.");

    for hidden in [draft, cancelled] {
        app.get(format!("/events/{}", hidden.slug)).await.assert_not_found();
        app.get(format!("/events/{}/ics", hidden.slug)).await.assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn the_social_description_decodes_entities_once(app: Application) -> laravel::Result<()> {
    let meetup = create!(Meetup::factory() {
        description: "<p>Have a project you&#039;re working on?</p>",
    })
    .await?;

    app.get(format!("/events/{}", meetup.slug))
        .await
        .assert_ok()
        .assert_see_html(r#"<meta property="og:description" content="Have a project you&#039;re working on?">"#)
        .assert_dont_see_html("&amp;#039;");

    Ok(())
}

#[laravel::test]
async fn a_guest_rsvps_with_their_name_and_email(app: Application) -> laravel::Result<()> {
    let meetup = Meetup::factory().create().await?;
    let page = format!("/events/{}", meetup.slug);

    let rsvp = app
        .post(format!("{page}/rsvp"))
        .form([("name", "Ada Tang"), ("email", "ada@example.com")])
        .await;
    rsvp.assert_redirect_to(&page);
    assert_eq!(rsvp_for(&meetup, "ada@example.com").await?.user_id, None);

    app.get(&page)
        .with_cookies_from(&rsvp)
        .await
        .assert_see("✓ YOU'RE GOING")
        .assert_see("save your profile?")
        .assert_see_html(r#"<span class="acc">1</span> so far"#)
        .assert_dont_see(r#"name="email""#);

    Ok(())
}

#[laravel::test]
async fn an_rsvp_needs_a_name_and_a_valid_email(app: Application) -> laravel::Result<()> {
    let meetup = Meetup::factory().create().await?;
    let page = format!("/events/{}", meetup.slug);

    app.post(format!("{page}/rsvp"))
        .from(&page)
        .form([("name", ""), ("email", "")])
        .await
        .assert_redirect_back_with_errors(&["name", "email"]);
    app.post(format!("{page}/rsvp"))
        .from(&page)
        .form([("name", "Ada"), ("email", "not-an-email")])
        .await
        .assert_invalid(&["email"])
        .assert_valid(&["name"]);

    assert_eq!(Rsvp::query().filter(Rsvp::meetup_id.eq(meetup.id)).count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn an_email_rsvps_to_an_event_once(app: Application) -> laravel::Result<()> {
    let meetup = Meetup::factory().create().await?;
    let other = Meetup::factory().create().await?;
    create!(Rsvp {
        meetup_id: meetup.id,
        name: "First Person",
        email: "duplicate@example.com",
    })
    .await?;
    let page = format!("/events/{}", meetup.slug);

    let duplicate = app
        .post(format!("{page}/rsvp"))
        .from(&page)
        .form([("name", "Someone Else"), ("email", "duplicate@example.com")])
        .await;
    duplicate
        .assert_redirect_back_with_errors(&["email"])
        .assert_invalid_messages(&[("email", "This email is already registered for this event.")]);
    app.get(&page)
        .with_cookies_from(&duplicate)
        .await
        .assert_see("This email is already registered for this event.")
        .assert_dont_see("save your profile?");

    app.post(format!("/events/{}/rsvp", other.slug))
        .form([("name", "Someone Else"), ("email", "duplicate@example.com")])
        .await
        .assert_redirect_to(format!("/events/{}", other.slug))
        .assert_valid(&["email"]);
    rsvp_for(&other, "duplicate@example.com").await?;

    Ok(())
}

#[laravel::test]
async fn a_member_rsvps_as_themselves(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { name: "Ada Tang", email: "ada@example.com" }).await?;
    let meetup = Meetup::factory().create().await?;
    let page = format!("/events/{}", meetup.slug);

    app.get(&page)
        .acting_as(&user)
        .await
        .assert_dont_see(r#"name="email""#)
        .assert_see("RSVP · 0 GOING");

    let rsvp = app.post(format!("{page}/rsvp")).acting_as(&user).await;
    rsvp.assert_redirect_to(&page);

    let saved = rsvp_for(&meetup, "ada@example.com").await?;
    assert_eq!((saved.name.as_str(), saved.user_id), ("Ada Tang", Some(user.id)));
    app.get(&page)
        .acting_as(&user)
        .with_cookies_from(&rsvp)
        .await
        .assert_see("✓ YOU'RE GOING")
        .assert_dont_see("save your profile?");

    Ok(())
}

#[laravel::test]
async fn a_guest_rsvp_links_to_the_member_with_that_email(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "ada@example.com", username: "ada" }).await?;
    let meetup = Meetup::factory().create().await?;
    let page = format!("/events/{}", meetup.slug);

    let rsvp = app
        .post(format!("{page}/rsvp"))
        .form([("name", "Ada Tang"), ("email", "ada@example.com")])
        .await;

    assert_eq!(rsvp_for(&meetup, "ada@example.com").await?.user_id, Some(user.id));
    app.get(&page)
        .with_cookies_from(&rsvp)
        .await
        .assert_see("✓ YOU'RE GOING")
        .assert_dont_see("save your profile?")
        .assert_see(r#"href="/members/ada""#);

    Ok(())
}

#[laravel::test]
async fn a_guest_saves_their_rsvp_as_an_account(app: Application) -> laravel::Result<()> {
    create!(User::factory() { username: "new-person" }).await?;
    let meetup = Meetup::factory().create().await?;
    let page = format!("/events/{}", meetup.slug);
    let rsvp = app
        .post(format!("{page}/rsvp"))
        .form([("name", "New Person"), ("email", "new@example.com")])
        .await;

    let short = app
        .post(format!("{page}/account"))
        .with_cookies_from(&rsvp)
        .form([("newPassword", "short")])
        .await;
    short
        .assert_redirect_to(&page)
        .assert_invalid(&["newPassword"])
        .assert_guest();
    app.get(&page)
        .with_cookies_from(&short)
        .await
        .assert_see("save your profile?")
        .assert_see("must be at least 8 characters");

    let account = app
        .post(format!("{page}/account"))
        .with_cookies_from(&short)
        .form([("newPassword", "password123")])
        .await;

    let user = User::first_where(User::email.eq("new@example.com")).await?.unwrap();
    account.assert_redirect_to(&page).assert_authenticated_as(&user);
    assert_eq!(user.name, "New Person");
    assert_eq!(
        user.username.as_deref(),
        Some("new-person1"),
        "the username skips a taken one"
    );
    assert!(laravel::hash::check("password123", &user.password).await);
    assert_eq!(rsvp_for(&meetup, "new@example.com").await?.user_id, Some(user.id));
    app.get(&page)
        .with_cookies_from(&account)
        .await
        .assert_see("✓ YOU'RE GOING")
        .assert_dont_see("save your profile?");

    Ok(())
}

#[laravel::test]
async fn skipping_the_account_offer_leaves_the_rsvp_a_guests(app: Application) -> laravel::Result<()> {
    let meetup = Meetup::factory().create().await?;
    let page = format!("/events/{}", meetup.slug);
    let rsvp = app
        .post(format!("{page}/rsvp"))
        .form([("name", "Anonymous Person"), ("email", "anon@example.com")])
        .await;

    let skip = app
        .post(format!("{page}/account"))
        .with_cookies_from(&rsvp)
        .form([("_method", "DELETE"), ("newPassword", "")])
        .await;
    skip.assert_redirect_to(&page).assert_guest();

    assert_eq!(rsvp_for(&meetup, "anon@example.com").await?.user_id, None);
    assert!(User::first_where(User::email.eq("anon@example.com")).await?.is_none());
    app.get(&page)
        .with_cookies_from(&skip)
        .await
        .assert_see("✓ YOU'RE GOING")
        .assert_dont_see("save your profile?");

    // Without an RSVP of their own in the session, nobody can claim the email.
    app.post(format!("{page}/account"))
        .form([("newPassword", "password123")])
        .await
        .assert_redirect_to(&page)
        .assert_guest();
    assert!(User::first_where(User::email.eq("anon@example.com")).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn the_calendar_file_matches_the_php_apps(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-12-04T06:00:00Z".parse::<laravel::time::Timestamp>()?);
    let meetup = create!(Meetup::factory() {
        title: "Rust; Build, Night",
        slug: "rust-build-night",
        description: "<p>Have a project you&#039;re working on?</p>\n<p>C:\\code</p>",
        location: "Troy Music Hall, 30 2nd St, Troy, NY",
        starts_at: LocalDateTime("2026-12-09T18:30:00".parse()?),
        ends_at: None,
    })
    .await?;

    let expected = [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//518.codes//EN",
        "CALSCALE:GREGORIAN",
        "METHOD:PUBLISH",
        "BEGIN:VEVENT",
        &format!("UID:{}@518.codes", meetup.id),
        "DTSTAMP:20261204T060000Z",
        "DTSTART:20261209T233000Z",
        "DTEND:20261210T013000Z",
        "SUMMARY:Rust\\\\; Build\\\\, Night",
        "LOCATION:Troy Music Hall\\\\, 30 2nd St\\\\, Troy\\\\, NY",
        "DESCRIPTION:Have a project you're working on?\\\\nC:\\\\code",
        &format!("URL:{}", laravel::url::to("/events/rust-build-night")),
        "END:VEVENT",
        "END:VCALENDAR",
    ]
    .join("\r\n");

    let response = app.get("/events/rust-build-night/ics").await;
    response
        .assert_ok()
        .assert_header("content-type", "text/calendar; charset=utf-8")
        .assert_download("rust-build-night.ics");
    assert_eq!(response.text(), expected);

    Ok(())
}

#[laravel::test]
async fn an_event_with_photos_opens_them_in_the_viewer(app: Application) -> laravel::Result<()> {
    let meetup = Meetup::factory().create().await?;
    app.get(format!("/events/{}", meetup.slug))
        .await
        .assert_ok()
        .assert_dont_see_html(r#"id="lightbox""#);

    create!(meetup.images() { path: "meetup-images/bar.jpg", alt: Some("The bar".to_owned()), order: 0u32 }).await?;
    create!(meetup.images() { path: "meetup-images/room.jpg", order: 1u32 }).await?;

    app.get(format!("/events/{}", meetup.slug))
        .await
        .assert_see_html(r#"id="lightbox""#)
        .assert_see_html(r#"id="lb-fullscreen""#)
        .assert_see_html(r#"href="/storage/meetup-images/bar.jpg" data-lightbox data-alt="The bar""#)
        .assert_see_html(r#"href="/storage/meetup-images/room.jpg" data-lightbox"#);

    Ok(())
}
