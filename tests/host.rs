//! Proposing an event on /host: the PHP app's HostEventTest.

use app::events::HostEventSubmitted;
use app::models::{LocalDateTime, Meetup, MeetupStatus};
use laravel::event;
use laravel::testing::prelude::*;

const PROPOSAL: [(&str, &str); 5] = [
    ("title", "Albany Rust Night"),
    ("location", "Troy Public Library, 100 2nd St, Troy, NY"),
    ("proposed_date", "2027-01-15T18:30"),
    ("description", "A casual evening about Rust and systems programming."),
    ("contact_email", "organiser@example.com"),
];

fn proposal(field: &str, value: &str) -> Vec<(&'static str, String)> {
    PROPOSAL
        .iter()
        .map(|(name, default)| {
            (
                *name,
                if *name == field {
                    value.to_owned()
                } else {
                    (*default).to_owned()
                },
            )
        })
        .collect()
}

#[laravel::test]
async fn the_host_page_renders(app: Application) {
    app.get("/host")
        .await
        .assert_ok()
        .assert_see("<title>host an event · 518.codes</title>")
        .assert_see("Host an event.")
        .assert_see_html(r#"name="proposed_date""#);
}

#[laravel::test]
async fn a_proposal_becomes_a_draft_and_alerts_the_organizers(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-12-04T15:00:00Z".parse::<laravel::time::Timestamp>()?);
    let events = event::fake();

    let response = app.post("/host").form(PROPOSAL).await;
    response.assert_redirect_to("/host");

    let meetup = Meetup::first_where(Meetup::title.eq("Albany Rust Night"))
        .await?
        .unwrap();
    assert_eq!(meetup.status, MeetupStatus::Draft);
    assert_eq!(meetup.contact_email.as_deref(), Some("organiser@example.com"));
    assert_eq!(meetup.location, "Troy Public Library, 100 2nd St, Troy, NY");
    assert_eq!(
        meetup.starts_at,
        LocalDateTime("2027-01-15T18:30:00".parse()?),
        "the wall-clock time typed"
    );
    assert_eq!(meetup.ends_at, None);
    let suffix = meetup.slug.strip_prefix("albany-rust-night-").unwrap();
    assert!(suffix.len() == 5 && suffix.chars().all(|c| c.is_ascii_alphanumeric()));
    events.assert_dispatched_where::<HostEventSubmitted>(|event| event.meetup.id == meetup.id);

    app.get("/host")
        .with_cookies_from(&response)
        .await
        .assert_see("You're on the list.")
        .assert_see("reach out to organiser@example.com within a few days")
        .assert_dont_see_html(r#"name="title""#);
    app.get(format!("/events/{}", meetup.slug)).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_proposal_needs_every_field(app: Application) -> laravel::Result<()> {
    let events = event::fake();

    app.post("/host")
        .from("/host")
        .await
        .assert_redirect_back_with_errors(&["title", "location", "proposed_date", "description", "contact_email"]);

    let long = "x".repeat(2001);
    app.post("/host")
        .form(proposal("description", &long))
        .await
        .assert_invalid(&["description"]);
    app.post("/host")
        .form(proposal("contact_email", "not-an-email"))
        .await
        .assert_invalid(&["contact_email"]);

    assert_eq!(Meetup::query().count().await?, 0);
    events.assert_not_dispatched::<HostEventSubmitted>();

    Ok(())
}

/// Laravel's `after:today` compares with midnight in the Capital Region: an evening later today
/// passes, and anything up to midnight this morning fails. 03:00 UTC is still the 3rd in New York.
#[laravel::test]
async fn a_proposed_date_must_be_after_the_start_of_today(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-12-04T03:00:00Z".parse::<laravel::time::Timestamp>()?);
    let _events = event::fake();

    for past in ["2026-12-03T00:00", "2026-12-02T18:30", "not a date"] {
        app.post("/host")
            .form(proposal("proposed_date", past))
            .await
            .assert_invalid(&["proposed_date"]);
    }
    app.post("/host")
        .form(proposal("proposed_date", "2026-12-03T21:00"))
        .await
        .assert_valid(&["proposed_date"])
        .assert_redirect_to("/host");

    Ok(())
}
