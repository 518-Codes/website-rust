//! The ski trip: its public page and sign-up form, and the admin page that runs it.

use app::mail::SkiTripSignupEmail;
use app::models::{CarpoolRole, LessonSlot, Meetup, ParticipationTier, SkiTrip, SkiTripSignup, SkiTripStatus, User};
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

const PAGE: &str = "/events/gore-mountain-2027";
const SIGNUPS: &str = "/events/gore-mountain-2027/signups";

/// Before both dates, at noon in New York.
fn before_the_trip(app: &Application) {
    travel(app, "2027-01-10T17:00:00Z");
}

fn travel(app: &Application, time: &str) {
    app.travel_to(time.parse::<Timestamp>().unwrap());
}

/// A valid form for someone driving alone, with `changes` replacing or adding fields.
fn form(changes: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    let mut form = vec![
        ("name", "Grace Hopper"),
        ("email", "grace@example.com"),
        ("dates[]", "primary"),
        ("tier", "own_gear"),
        ("carpool_role", "solo"),
    ];
    form.retain(|(name, _)| !changes.iter().any(|(changed, _)| changed == name));
    form.extend(changes);
    form
}

async fn set_status(status: SkiTripStatus) -> laravel::Result<SkiTrip> {
    let mut trip = SkiTrip::current().await?;
    update!(trip { status }).await?;
    Ok(trip)
}

#[laravel::test]
async fn a_guest_signs_up_and_gets_a_confirmation(app: Application) -> laravel::Result<()> {
    before_the_trip(&app);
    let mail = mail::fake();

    let response = app
        .post(SIGNUPS)
        .form(form(&[
            ("email", "Grace@Example.com"),
            ("phone", "518-555-0100"),
            ("dates[]", "primary"),
            ("dates[]", "backup"),
            ("tier", "first_timer"),
            ("lesson_slot", "afternoon"),
            ("carpool_role", "driver"),
            ("carpool_seats", "3"),
            ("carries_gear", "1"),
            ("departure_area", "Troy"),
            ("notes", "Bringing <b>snacks</b>"),
        ]))
        .await;
    response.assert_redirect_to(PAGE);

    let signup = SkiTripSignup::query().first_or_fail().await?;
    assert_eq!(signup.email, "grace@example.com");
    assert!(signup.attends_primary && signup.attends_backup && signup.carries_gear);
    assert_eq!(signup.tier, ParticipationTier::FirstTimer);
    assert_eq!(signup.lesson_slot, Some(LessonSlot::Afternoon));
    assert_eq!(signup.carpool_seats, Some(3));
    assert_eq!(signup.notes.as_deref(), Some("Bringing <b>snacks</b>"));

    app.get(PAGE)
        .with_cookies_from(&response)
        .await
        .assert_see("You're signed up, Grace Hopper.")
        .assert_see("Sat, Jan 30 and Sat, Feb 6")
        .assert_see("I can drive others (3 open seats)")
        .assert_see_html("dates=20270130T073000%2F20270130T183000")
        .assert_see_html("text=HOLD+%28weather+backup%29")
        .assert_dont_see_html(r#"id="trip-form""#);
    mail.assert_queued_where::<SkiTripSignupEmail>(|sent| {
        let html = sent.html().unwrap_or_default();
        sent.has_to("grace@example.com")
            && html.contains("Afternoon (12:30–2:30 PM)")
            && html.contains("Hold off on buying tickets")
            && !html.contains("snacks")
    });

    Ok(())
}

#[laravel::test]
async fn signing_up_again_replaces_every_answer(app: Application) -> laravel::Result<()> {
    before_the_trip(&app);
    let _mail = mail::fake();
    app.post(SIGNUPS)
        .form(form(&[
            ("dates[]", "primary"),
            ("dates[]", "backup"),
            ("phone", "518-555-0100"),
            ("carpool_role", "driver"),
            ("carpool_seats", "3"),
            ("carries_gear", "1"),
            ("departure_area", "Troy"),
        ]))
        .await
        .assert_valid(&[]);

    app.post(SIGNUPS)
        .form(form(&[
            ("email", "GRACE@example.com"),
            ("dates[]", "backup"),
            ("carpool_role", "rider"),
            ("departure_area", "Albany"),
        ]))
        .await
        .assert_valid(&[]);

    let signups = SkiTripSignup::all().await?;
    assert_eq!(signups.len(), 1);
    let signup = &signups[0];
    assert!(!signup.attends_primary && signup.attends_backup);
    assert_eq!(signup.carpool_role, CarpoolRole::Rider);
    assert_eq!(signup.departure_area.as_deref(), Some("Albany"));
    assert_eq!((signup.carpool_seats, signup.carries_gear), (None, false));
    assert_eq!(signup.phone, None);

    Ok(())
}

#[laravel::test]
async fn the_form_asks_for_what_the_carpool_role_needs(app: Application) -> laravel::Result<()> {
    before_the_trip(&app);
    let _mail = mail::fake();
    let driver = |seats| {
        form(&[
            ("carpool_role", "driver"),
            ("departure_area", "Troy"),
            ("carpool_seats", seats),
        ])
    };

    app.post(SIGNUPS).from(PAGE).await.assert_redirect_back_with_errors(&[
        "name",
        "email",
        "dates",
        "tier",
        "carpool_role",
    ]);
    app.post(SIGNUPS)
        .form(form(&[("carpool_role", "driver")]))
        .await
        .assert_invalid(&["carpool_seats", "departure_area"]);
    app.post(SIGNUPS)
        .form(form(&[("carpool_role", "rider")]))
        .await
        .assert_invalid(&["departure_area"])
        .assert_valid(&["carpool_seats"]);
    for seats in ["0", "7"] {
        app.post(SIGNUPS)
            .form(driver(seats))
            .await
            .assert_invalid(&["carpool_seats"]);
    }
    app.post(SIGNUPS)
        .form(form(&[("website", "https://spam.example")]))
        .await
        .assert_invalid(&["website"]);
    app.assert_database_count("rust_ski_trip_signups", 0).await;

    app.post(SIGNUPS).form(driver("6")).await.assert_valid(&[]);

    Ok(())
}

#[laravel::test]
async fn answers_to_questions_the_form_hides_are_dropped(app: Application) -> laravel::Result<()> {
    before_the_trip(&app);
    let _mail = mail::fake();

    app.post(SIGNUPS)
        .form(form(&[
            ("lesson_slot", "morning"),
            ("carpool_seats", "4"),
            ("carries_gear", "1"),
            ("departure_area", "Troy"),
        ]))
        .await
        .assert_valid(&[]);

    let signup = SkiTripSignup::query().first_or_fail().await?;
    assert_eq!(signup.lesson_slot, None);
    assert_eq!((signup.carpool_seats, signup.carries_gear), (None, false));
    assert_eq!(signup.departure_area, None);

    Ok(())
}

#[laravel::test]
async fn the_page_counts_the_planned_date_and_names_nobody(app: Application) -> laravel::Result<()> {
    before_the_trip(&app);
    let trip = SkiTrip::current().await?;
    let driver = |name: &'static str, primary, backup, seats: u32| {
        create!(SkiTripSignup::factory() {
            ski_trip_id: trip.id,
            name,
            email: format!("{name}@example.com"),
            phone: Some("518-555-0199".to_owned()),
            attends_primary: primary,
            attends_backup: backup,
            carpool_role: CarpoolRole::Driver,
            carpool_seats: Some(seats),
        })
    };
    driver("janonly", true, false, 2).await?;
    driver("febonly", false, true, 5).await?;
    driver("bothdates", true, true, 1).await?;
    create!(SkiTripSignup::factory() { ski_trip_id: trip.id, attends_primary: false, carpool_role: CarpoolRole::Rider })
        .await?;

    let headcount = trip.headcount().await?;
    assert_eq!((headcount.primary, headcount.backup), (2, 3));
    assert_eq!((headcount.open_seats, headcount.riders), (3, 0));
    app.get(PAGE)
        .await
        .assert_ok()
        .assert_see_html("<dt>open carpool seats (Sat, Jan 30)</dt><dd>3</dd>")
        .assert_dont_see("@example.com")
        .assert_dont_see("518-555-0199")
        .assert_dont_see("janonly");

    let headcount = set_status(SkiTripStatus::MovedBackup).await?.headcount().await?;
    assert_eq!((headcount.open_seats, headcount.riders), (6, 1));

    Ok(())
}

#[laravel::test]
async fn sign_ups_follow_the_status_and_the_calendar(app: Application) -> laravel::Result<()> {
    before_the_trip(&app);
    let _mail = mail::fake();

    set_status(SkiTripStatus::MovedBackup).await?;
    app.get(PAGE)
        .await
        .assert_see("Weather shift")
        .assert_see_html(r#"value="backup""#)
        .assert_dont_see_html(r#"value="primary""#);
    app.post(SIGNUPS).form(form(&[])).await.assert_invalid(&["dates"]);

    set_status(SkiTripStatus::Cancelled).await?;
    app.get(PAGE)
        .await
        .assert_see("sign-ups are closed")
        .assert_dont_see_html(r#"id="trip-form""#);
    app.post(SIGNUPS).form(form(&[])).await.assert_redirect_to(PAGE);
    app.assert_database_count("rust_ski_trip_signups", 0).await;

    // 11:30 PM on February 6 in New York, already the 7th in UTC, and then half an hour later...
    set_status(SkiTripStatus::Planning).await?;
    travel(&app, "2027-02-07T04:30:00Z");
    app.get(PAGE)
        .await
        .assert_see_html(r#"value="backup""#)
        .assert_dont_see_html(r#"value="primary""#);
    travel(&app, "2027-02-07T05:00:00Z");
    app.get(PAGE).await.assert_see("sign-ups are closed");

    Ok(())
}

#[laravel::test]
async fn an_admin_makes_the_go_call(app: Application) -> laravel::Result<()> {
    before_the_trip(&app);
    let admin = User::factory().admin().create().await?;

    app.get(PAGE)
        .await
        .assert_see("Hold off on buying tickets")
        .assert_dont_see("BOOK ON GOREMOUNTAIN.COM");
    app.put("/admin/ski-trip")
        .acting_as(&admin)
        .form([("status", "go_primary"), ("banner_message", "")])
        .await
        .assert_redirect();
    app.get(PAGE)
        .await
        .assert_see("IT'S A GO for Saturday, Jan 30!")
        .assert_see("BOOK ON GOREMOUNTAIN.COM");

    app.put("/admin/ski-trip")
        .acting_as(&admin)
        .form([("status", "go_primary"), ("banner_message", "GO! <i>Powder</i> day.")])
        .await
        .assert_redirect();
    app.get(PAGE)
        .await
        .assert_see("GO! <i>Powder</i> day.")
        .assert_dont_see("IT'S A GO");

    Ok(())
}

#[laravel::test]
async fn an_admin_filters_exports_and_deletes_sign_ups(app: Application) -> laravel::Result<()> {
    before_the_trip(&app);
    let admin = User::factory().admin().create().await?;
    let trip = SkiTrip::current().await?;
    create!(SkiTripSignup::factory() {
        ski_trip_id: trip.id,
        name: "=HYPERLINK(\"https://evil.example\")",
        email: "driver@example.com",
        phone: Some("+1 518 555 0100".to_owned()),
        attends_backup: false,
        carpool_role: CarpoolRole::Driver,
        carpool_seats: Some(2),
    })
    .await?;
    let rider = create!(SkiTripSignup::factory() {
        ski_trip_id: trip.id,
        name: "Renée",
        email: "rider@example.com",
        carpool_role: CarpoolRole::Rider,
    })
    .await?;

    for _ in 0..5 {
        create!(SkiTripSignup::factory() { ski_trip_id: trip.id, attends_backup: false }).await?;
    }

    // The emails to copy come from every page, not only the one shown...
    app.get("/admin/ski-trip?date=primary&per_page=5")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/ski-trip/Show")
        .has_count("signups.data", 5)
        .has_count("emails", 7);
    app.get("/admin/ski-trip?date=backup")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("emails", json!(["rider@example.com"]));
    app.get("/admin/ski-trip?carpool_role=driver&tier=own_gear")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("emails", json!(["driver@example.com"]));

    app.get("/admin/ski-trip/export?date=primary")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_download("ski-trip-signups.csv")
        .assert_see_html(r#""'=HYPERLINK(""https://evil.example"")","driver@example.com","'+1 518 555 0100""#)
        .assert_see_html(r#""Renée","rider@example.com""#);
    app.get("/admin/ski-trip/export?date=backup")
        .acting_as(&admin)
        .await
        .assert_dont_see_html("driver@example.com");

    app.delete("/admin/ski-trip/signups")
        .acting_as(&admin)
        .json(json!({ "ids": [rider.id] }))
        .await;
    app.assert_model_missing(&rider).await;
    app.assert_database_count("rust_ski_trip_signups", 6).await;

    Ok(())
}

#[laravel::test]
async fn only_admins_reach_the_sign_ups(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let trip = SkiTrip::current().await?;
    let signup = create!(SkiTripSignup::factory() { ski_trip_id: trip.id }).await?;

    for url in ["/admin/ski-trip", "/admin/ski-trip/export"] {
        app.get(url).await.assert_redirect_to("/admin/login");
        app.get(url).acting_as(&member).await.assert_forbidden();
    }
    app.put("/admin/ski-trip")
        .acting_as(&member)
        .form([("status", "cancelled")])
        .await
        .assert_forbidden();
    app.delete("/admin/ski-trip/signups")
        .acting_as(&member)
        .json(json!({ "ids": [signup.id] }))
        .await
        .assert_forbidden();
    app.assert_model_exists(&signup).await;

    Ok(())
}

/// Organizers list the trip on /events by publishing a meetup with its slug.
#[laravel::test]
async fn a_meetup_with_the_trips_slug_leads_to_the_trip(app: Application) -> laravel::Result<()> {
    before_the_trip(&app);
    create!(Meetup::factory() { title: "Gore Mountain Ski Day", slug: "gore-mountain-2027" }).await?;

    app.get("/events")
        .await
        .assert_see_html(r#"href="/events/gore-mountain-2027""#);
    app.get(PAGE).await.assert_ok().assert_see_html(r#"id="trip-form""#);
    app.get("/ski").await.assert_redirect_to(PAGE);

    Ok(())
}
