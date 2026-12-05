//! What the app does as a side effect: the PHP app's tests/Feature/Notifications (RsvpObserverTest,
//! MeetupObserverTest, UserObserverTest, HostEventSubmittedTest, SendMeetupRemindersTest,
//! MailWhatToExpectTest, PreviewMailCommandTest). Mail and Discord never leave the test: `mail::fake`
//! records the email and `client::fake` the Discord posts.

use app::mail::{EventDetails, MeetupAnnouncementEmail, MeetupReminderEmail, PostCommentEmail, RsvpConfirmationEmail};
use app::models::{LocalDateTime, Meetup, MeetupStatus, NotificationPreferences, Rsvp, User};
use laravel::http::client::{self, HttpFake};
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::Value;

const WEBHOOK: &str = "https://discord.test/webhook";

fn with_discord() -> Application {
    app::testing::configure()
        .with_env("DISCORD_WEBHOOK_URL", WEBHOOK)
        .create()
}

fn preferences(change: impl FnOnce(&mut NotificationPreferences)) -> Option<NotificationPreferences> {
    let mut preferences = NotificationPreferences::default();
    change(&mut preferences);

    Some(preferences)
}

fn from_now(offset: laravel::time::Span) -> LocalDateTime {
    laravel::now().checked_add(offset).unwrap().into()
}

/// The Discord posts whose embed title matches, as their JSON bodies.
fn discord_posts(http: &HttpFake, title: &str) -> Vec<Value> {
    http.sent()
        .iter()
        .filter(|request| request.url() == WEBHOOK)
        .map(|request| request.data().clone())
        .filter(|body| body["embeds"][0]["title"] == title)
        .collect()
}

fn field<'a>(post: &'a Value, name: &str) -> &'a str {
    post["embeds"][0]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|field| field["name"] == name)
        .unwrap_or_else(|| panic!("no `{name}` field in {post}"))["value"]
        .as_str()
        .unwrap()
}

async fn published_meetup() -> laravel::Result<Meetup> {
    create!(Meetup::factory() { title: "Test Meetup", starts_at: from_now(7.days()) }).await
}

async fn rsvp_as_guest(app: &Application, meetup: &Meetup, name: &str, email: &str) {
    app.post(format!("/events/{}/rsvp", meetup.slug))
        .form([("name", name), ("email", email)])
        .await
        .assert_redirect();
}

// RsvpObserverTest

#[laravel::test]
async fn an_rsvp_confirms_to_a_registered_member(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let meetup = published_meetup().await?;
    let mail = mail::fake();

    app.post(format!("/events/{}/rsvp", meetup.slug))
        .acting_as(&user)
        .await
        .assert_redirect();

    mail.assert_queued_times::<RsvpConfirmationEmail>(1);
    mail.assert_queued_where::<RsvpConfirmationEmail>(|sent| {
        sent.has_to(&user.email)
            && sent.subject() == "You're registered for Test Meetup!"
            && sent.mailable().name == user.name
    });

    Ok(())
}

#[laravel::test]
async fn an_rsvp_confirms_to_a_guest_email(app: Application) -> laravel::Result<()> {
    let meetup = published_meetup().await?;
    let mail = mail::fake();

    rsvp_as_guest(&app, &meetup, "Guest User", "guest@example.com").await;

    mail.assert_queued_times::<RsvpConfirmationEmail>(1);
    mail.assert_queued_where::<RsvpConfirmationEmail>(|sent| {
        sent.has_to("guest@example.com") && sent.mailable().name == "Guest User"
    });

    Ok(())
}

#[laravel::test]
async fn a_guest_rsvp_with_a_members_email_follows_the_members_preferences(app: Application) -> laravel::Result<()> {
    create!(User::factory() {
        email: "quiet@example.com",
        stored_notification_preferences: preferences(|preferences| preferences.rsvp_confirmation = false),
    })
    .await?;
    let meetup = published_meetup().await?;
    let mail = mail::fake();

    rsvp_as_guest(&app, &meetup, "Quiet Member", "quiet@example.com").await;

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_member_who_opted_out_of_rsvp_confirmations_gets_no_email(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        stored_notification_preferences: preferences(|preferences| preferences.rsvp_confirmation = false),
    })
    .await?;
    let meetup = published_meetup().await?;
    let mail = mail::fake();

    app.post(format!("/events/{}/rsvp", meetup.slug))
        .acting_as(&user)
        .await
        .assert_redirect();

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = with_discord)]
async fn an_rsvp_alerts_the_organizers_on_discord(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { username: "ada", email: "ada@example.com" }).await?;
    let meetup = create!(Meetup::factory() {
        title: "Test Meetup",
        starts_at: LocalDateTime("2027-01-15T18:30:00".parse()?),
    })
    .await?;
    let http = client::fake();
    let _mail = mail::fake();

    app.post(format!("/events/{}/rsvp", meetup.slug))
        .acting_as(&user)
        .await
        .assert_redirect();
    rsvp_as_guest(&app, &meetup, "Ada Tang", "tang@example.com").await;

    let posts = discord_posts(&http, "Ada Tang");
    let [post] = &posts[..] else {
        panic!("expected one alert for the guest, got {posts:?}")
    };
    assert_eq!(post["content"], "🎟️ New RSVP");
    assert_eq!(post["embeds"][0]["color"], 0x5EFC8D);
    assert_eq!(field(post, "Name"), "Ada Tang");
    assert_eq!(field(post, "Email"), "tang@example.com");
    assert_eq!(field(post, "Account"), "Guest");
    assert_eq!(
        field(post, "Event"),
        format!(
            "[Test Meetup]({})",
            laravel::url::to(&format!("/admin/meetups/{}/edit", meetup.id))
        )
    );
    assert_eq!(field(post, "Event Date"), "Jan 15, 2027 6:30pm");
    assert_eq!(field(post, "Total RSVPs"), "2");

    let member = &discord_posts(&http, &user.name)[0];
    assert_eq!(field(member, "Account"), "@ada");
    assert_eq!(field(member, "Total RSVPs"), "1");

    Ok(())
}

// UserObserverTest

#[laravel::test(app = with_discord)]
async fn a_new_user_alerts_the_organizers_on_discord(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    let user = create!(User::factory() { name: "Luigi B", username: "luigi", email: "luigi@example.com" }).await?;

    let posts = discord_posts(&http, "Luigi B");
    let [post] = &posts[..] else {
        panic!("expected one alert, got {posts:?}")
    };
    assert_eq!(post["content"], "👤 New member registered");
    assert_eq!(post["embeds"][0]["color"], 0x5EFC8D);
    assert_eq!(
        post["embeds"][0]["url"],
        laravel::url::to(&format!("/admin/users/{}/edit", user.id))
    );
    assert_eq!(field(post, "Email"), "luigi@example.com");
    assert_eq!(field(post, "Username"), "@luigi");
    assert_eq!(field(post, "Joined"), user.created_at.format("%b %-d, %Y %-I:%M%P"));
    let _ = app;

    Ok(())
}

#[laravel::test]
async fn discord_alerts_do_nothing_without_a_webhook_url(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    User::factory().create().await?;
    let meetup = published_meetup().await?;
    rsvp_as_guest(&app, &meetup, "Ada Tang", "ada@example.com").await;

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = with_discord)]
async fn a_failing_discord_webhook_does_not_fail_the_request(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("discord.test/*", client::failed_connection());
    let meetup = published_meetup().await?;

    rsvp_as_guest(&app, &meetup, "Ada Tang", "ada@example.com").await;

    Ok(())
}

// HostEventSubmittedTest

#[laravel::test(app = with_discord)]
async fn a_proposal_alerts_the_organizers_on_discord(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-12-04T15:00:00Z".parse::<laravel::time::Timestamp>()?);
    let http = client::fake();

    app.post("/host")
        .form([
            ("title", "My Meetup"),
            ("location", "Troy, NY"),
            ("proposed_date", "2027-01-15T18:30"),
            ("description", "A great event."),
            ("contact_email", "host@example.com"),
        ])
        .await
        .assert_redirect_to("/host");

    let meetup = Meetup::first_where(Meetup::title.eq("My Meetup")).await?.unwrap();
    let posts = discord_posts(&http, "My Meetup");
    let [post] = &posts[..] else {
        panic!("expected one alert, got {posts:?}")
    };
    assert_eq!(post["content"], "📋 New host event submission");
    assert_eq!(post["embeds"][0]["color"], 0xFFB627);
    assert_eq!(
        post["embeds"][0]["url"],
        laravel::url::to(&format!("/admin/meetups/{}/edit", meetup.id))
    );
    assert_eq!(field(post, "Contact"), "host@example.com");
    assert_eq!(field(post, "Proposed Date"), "Jan 15, 2027");
    assert_eq!(field(post, "Location"), "Troy, NY");
    assert_eq!(field(post, "Description"), "A great event.");
    assert_eq!(
        post["embeds"][0]["footer"]["text"],
        "Review and publish in the admin panel"
    );

    Ok(())
}

#[laravel::test(app = with_discord)]
async fn a_long_proposal_description_is_cut_to_300_characters(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-12-04T15:00:00Z".parse::<laravel::time::Timestamp>()?);
    let http = client::fake();
    let long = "word ".repeat(100);

    app.post("/host")
        .form([
            ("title", "Long One"),
            ("location", "Troy, NY"),
            ("proposed_date", "2027-01-15T18:30"),
            ("description", long.trim()),
            ("contact_email", "host@example.com"),
        ])
        .await
        .assert_redirect_to("/host");

    let post = &discord_posts(&http, "Long One")[0];
    let description = field(post, "Description");
    assert!(description.ends_with("..."), "{description}");
    assert_eq!(
        description.chars().count(),
        299 + 3,
        "300 characters, trimmed, plus the ellipsis"
    );

    Ok(())
}

// MeetupObserverTest

#[laravel::test]
async fn publishing_a_draft_announces_it_to_members_who_want_announcements(app: Application) -> laravel::Result<()> {
    let opted_in = User::factory().create().await?;
    let default_preferences =
        create!(User::factory() { stored_notification_preferences: None::<NotificationPreferences> }).await?;
    let opted_out = create!(User::factory() {
        stored_notification_preferences: preferences(|preferences| preferences.announcements = false),
    })
    .await?;
    let mut meetup = create!(Meetup::factory().draft() { title: "Fresh Meetup" }).await?;
    let mail = mail::fake();

    update!(meetup {
        status: MeetupStatus::Published
    })
    .await?;

    mail.assert_queued_times::<MeetupAnnouncementEmail>(2);
    mail.assert_queued_where::<MeetupAnnouncementEmail>(|sent| {
        sent.has_to(&opted_in.email) && sent.subject() == "New meetup: Fresh Meetup"
    });
    mail.assert_queued_where::<MeetupAnnouncementEmail>(|sent| sent.has_to(&default_preferences.email));
    assert!(
        mail.queued::<MeetupAnnouncementEmail>()
            .iter()
            .all(|sent| !sent.has_to(&opted_out.email)),
        "a member who turned announcements off gets nothing"
    );
    let _ = app;

    Ok(())
}

#[laravel::test]
async fn publishing_from_cancelled_announces_it_too(app: Application) -> laravel::Result<()> {
    User::factory().create().await?;
    let mut meetup = Meetup::factory().cancelled().create().await?;
    let mail = mail::fake();

    update!(meetup {
        status: MeetupStatus::Published
    })
    .await?;

    mail.assert_queued_times::<MeetupAnnouncementEmail>(1);
    let _ = app;

    Ok(())
}

#[laravel::test]
async fn saving_another_field_does_not_announce(app: Application) -> laravel::Result<()> {
    User::factory().create().await?;
    let mut meetup = published_meetup().await?;
    let mail = mail::fake();

    update!(meetup { title: "Updated Title" }).await?;

    mail.assert_nothing_sent();
    let _ = app;

    Ok(())
}

#[laravel::test]
async fn publishing_an_already_published_meetup_does_not_announce_again(app: Application) -> laravel::Result<()> {
    User::factory().create().await?;
    let mut meetup = published_meetup().await?;
    let mail = mail::fake();

    update!(meetup {
        status: MeetupStatus::Published
    })
    .await?;

    mail.assert_nothing_sent();
    let _ = app;

    Ok(())
}

#[laravel::test]
async fn unpublishing_or_cancelling_does_not_announce(app: Application) -> laravel::Result<()> {
    User::factory().create().await?;
    let mut meetup = published_meetup().await?;
    let mail = mail::fake();

    update!(meetup {
        status: MeetupStatus::Cancelled
    })
    .await?;
    update!(meetup {
        status: MeetupStatus::Draft
    })
    .await?;

    mail.assert_nothing_sent();
    let _ = app;

    Ok(())
}

#[laravel::test]
async fn publishing_a_draft_in_the_admin_panel_announces_it(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let member = User::factory().create().await?;
    let draft = Meetup::factory().draft().create().await?;
    let mail = mail::fake();
    let form = [
        ("title", draft.title.as_str()),
        ("slug", draft.slug.as_str()),
        ("description", "<p>A draft.</p>"),
        ("location", "1 Washington Ave, Albany, NY"),
        ("latitude", "42.65"),
        ("longitude", "-73.75"),
        ("starts_at", "2027-06-01T18:00"),
        ("status", "published"),
    ];

    app.put(format!("/admin/meetups/{}", draft.id))
        .acting_as(&admin)
        .form(form)
        .await
        .assert_redirect();

    mail.assert_queued_times::<MeetupAnnouncementEmail>(2);
    mail.assert_queued_where::<MeetupAnnouncementEmail>(|sent| sent.has_to(&member.email));
    assert_eq!(Meetup::find_or_fail(draft.id).await?.status, MeetupStatus::Published);

    Ok(())
}

#[laravel::test(app = with_discord)]
async fn publishing_a_meetup_alerts_the_organizers_on_discord(app: Application) -> laravel::Result<()> {
    let mut meetup = create!(Meetup::factory().draft() {
        title: "Fresh Meetup",
        slug: "fresh-meetup",
        location: "Troy Music Hall",
        starts_at: LocalDateTime("2027-02-02T18:30:00".parse()?),
    })
    .await?;
    create!(Rsvp {
        meetup_id: meetup.id,
        name: "Early Bird",
        email: "early@example.com"
    })
    .await?;
    let http = client::fake();
    let _mail = mail::fake();

    update!(meetup {
        status: MeetupStatus::Published
    })
    .await?;

    let posts = discord_posts(&http, "Fresh Meetup");
    let [post] = &posts[..] else {
        panic!("expected one alert, got {posts:?}")
    };
    assert_eq!(post["content"], "🚀 Meetup published");
    assert_eq!(post["embeds"][0]["color"], 0x5EFC8D);
    assert_eq!(
        post["embeds"][0]["url"],
        laravel::url::to(&format!("/admin/meetups/{}/edit", meetup.id))
    );
    assert_eq!(field(post, "Date"), "Feb 2, 2027 6:30pm");
    assert_eq!(field(post, "Location"), "Troy Music Hall");
    assert_eq!(field(post, "RSVPs so far"), "1");
    assert_eq!(field(post, "Public URL"), laravel::url::to("/events/fresh-meetup"));
    let _ = app;

    Ok(())
}

// SendMeetupRemindersTest

async fn remindable(
    starts_in: laravel::time::Span,
    change: impl FnOnce(&mut NotificationPreferences),
) -> laravel::Result<(User, Meetup, Rsvp)> {
    let user = create!(User::factory() { stored_notification_preferences: preferences(change) }).await?;
    let meetup = create!(Meetup::factory() { starts_at: from_now(starts_in) }).await?;
    let rsvp = create!(Rsvp {
        meetup_id: meetup.id,
        user_id: user.id,
        name: user.name.clone(),
        email: user.email.clone()
    })
    .await?;

    Ok((user, meetup, rsvp))
}

#[laravel::test]
async fn the_24h_reminder_notifies_opted_in_members_a_day_before(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (user, meetup, rsvp) = remindable(24.hours(), |_| {}).await?;
    let mail = mail::fake();

    app.command("notifications:send-reminders --timing=24h")
        .await
        .assert_successful();

    mail.assert_queued_times::<MeetupReminderEmail>(1);
    mail.assert_queued_where::<MeetupReminderEmail>(|sent| {
        sent.has_to(&user.email)
            && sent.mailable().timing == "24h"
            && sent.subject() == format!("Reminder: {} is tomorrow", meetup.title)
    });
    let rsvp = Rsvp::find_or_fail(rsvp.id).await?;
    assert_eq!(rsvp.reminder_24h_sent_at, Some(LocalDateTime::now()));
    assert_eq!(rsvp.reminder_1h_sent_at, None, "the other reminder is still due");

    Ok(())
}

#[laravel::test]
async fn the_1h_reminder_notifies_opted_in_members_an_hour_before(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (user, meetup, rsvp) = remindable(1.hours(), |_| {}).await?;
    let mail = mail::fake();

    app.command("notifications:send-reminders --timing=1h")
        .await
        .assert_successful();

    mail.assert_queued_where::<MeetupReminderEmail>(|sent| {
        sent.has_to(&user.email)
            && sent.mailable().timing == "1h"
            && sent.subject() == format!("Reminder: {} is in one hour", meetup.title)
    });
    let rsvp = Rsvp::find_or_fail(rsvp.id).await?;
    assert_eq!(rsvp.reminder_1h_sent_at, Some(LocalDateTime::now()));
    assert_eq!(rsvp.reminder_24h_sent_at, None);

    Ok(())
}

#[laravel::test]
async fn reminders_are_skipped_for_members_who_opted_out(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (.., rsvp) = remindable(24.hours(), |preferences| preferences.reminders_enabled = false).await?;
    let mail = mail::fake();

    app.command("notifications:send-reminders --timing=24h")
        .await
        .assert_successful();

    mail.assert_nothing_sent();
    assert_eq!(Rsvp::find_or_fail(rsvp.id).await?.reminder_24h_sent_at, None);

    Ok(())
}

#[laravel::test]
async fn reminders_are_skipped_for_a_timing_the_member_left_out(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    remindable(24.hours(), |preferences| {
        preferences.reminder_timing = vec!["1h".into()]
    })
    .await?;
    let mail = mail::fake();

    app.command("notifications:send-reminders --timing=24h")
        .await
        .assert_successful();

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_second_run_in_the_same_window_does_not_remind_again(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    remindable(24.hours(), |_| {}).await?;
    let mail = mail::fake();

    app.command("notifications:send-reminders --timing=24h")
        .await
        .assert_successful();
    app.command("notifications:send-reminders --timing=24h")
        .await
        .assert_successful();

    mail.assert_queued_times::<MeetupReminderEmail>(1);

    Ok(())
}

#[laravel::test]
async fn reminders_cover_the_window_and_nothing_outside_it(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let mail = mail::fake();
    for (minutes, reminded) in [
        (23 * 60 + 44, false),
        (23 * 60 + 45, true),
        (24 * 60 + 15, true),
        (24 * 60 + 16, false),
    ] {
        let (user, ..) = remindable(minutes.minutes(), |_| {}).await?;

        app.command("notifications:send-reminders --timing=24h")
            .await
            .assert_successful();

        let sent = mail
            .queued::<MeetupReminderEmail>()
            .iter()
            .any(|sent| sent.has_to(&user.email));
        assert_eq!(sent, reminded, "a meetup {minutes} minutes away");
    }

    Ok(())
}

#[laravel::test]
async fn the_1h_window_runs_from_45_to_75_minutes(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let mail = mail::fake();
    for (minutes, reminded) in [(44, false), (45, true), (75, true), (76, false)] {
        let (user, ..) = remindable(minutes.minutes(), |_| {}).await?;

        app.command("notifications:send-reminders --timing=1h")
            .await
            .assert_successful();

        let sent = mail
            .queued::<MeetupReminderEmail>()
            .iter()
            .any(|sent| sent.has_to(&user.email));
        assert_eq!(sent, reminded, "a meetup {minutes} minutes away");
    }

    Ok(())
}

#[laravel::test]
async fn only_published_meetups_get_reminders(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = User::factory().create().await?;
    for meetup in [
        create!(Meetup::factory().draft() { starts_at: from_now(24.hours()) }).await?,
        create!(Meetup::factory().cancelled() { starts_at: from_now(24.hours()) }).await?,
    ] {
        create!(Rsvp {
            meetup_id: meetup.id,
            user_id: user.id,
            name: user.name.clone(),
            email: user.email.clone()
        })
        .await?;
    }
    let mail = mail::fake();

    app.command("notifications:send-reminders --timing=24h")
        .await
        .assert_successful();

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn guest_rsvps_and_repeat_rsvps_get_one_reminder_at_most(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (user, meetup, _) = remindable(24.hours(), |_| {}).await?;
    create!(Rsvp {
        meetup_id: meetup.id,
        name: "Guest",
        email: "guest@example.com"
    })
    .await?;
    create!(Rsvp {
        meetup_id: meetup.id,
        user_id: user.id,
        name: user.name.clone(),
        email: "second@example.com"
    })
    .await?;
    let mail = mail::fake();

    app.command("notifications:send-reminders --timing=24h")
        .await
        .assert_successful();

    mail.assert_queued_times::<MeetupReminderEmail>(1);
    mail.assert_queued_where::<MeetupReminderEmail>(|sent| sent.has_to(&user.email));

    Ok(())
}

#[laravel::test]
async fn an_unknown_timing_fails(app: Application) {
    app.command("notifications:send-reminders --timing=2h")
        .await
        .assert_failed()
        .assert_error_output_contains("Invalid timing: 2h");
}

#[laravel::test]
async fn the_scheduler_runs_both_reminders_every_fifteen_minutes(app: Application) {
    app.command("schedule:list")
        .await
        .assert_successful()
        .assert_output_contains("*/15 * * * *")
        .assert_output_contains("notifications:send-reminders --timing=24h")
        .assert_output_contains("notifications:send-reminders --timing=1h")
        // Like the PHP app, nothing else is scheduled: a task would wake a scaled-to-zero Laravel
        // Cloud environment for nothing.
        .assert_output_missing("inspire");
}

// MailWhatToExpectTest

async fn meetup_expecting(html: &str) -> laravel::Result<Meetup> {
    create!(Meetup::factory() { what_to_expect: Some(html.to_owned()) }).await
}

const EXPECTATION: &str = "<p>Bring a laptop if you&#039;ve got one.</p>";

#[laravel::test]
async fn the_announcement_shows_what_to_expect_as_plain_text(_app: Application) -> laravel::Result<()> {
    let event = EventDetails::new(&meetup_expecting(EXPECTATION).await?);

    let email = mail::render(MeetupAnnouncementEmail { event })?;

    for body in [email.html().unwrap(), email.text().unwrap()] {
        assert!(body.contains("Bring a laptop if you"), "{body}");
        assert!(!body.contains("<p>Bring"), "{body}");
    }
    assert!(email.text().unwrap().contains("Bring a laptop if you've got one."));

    Ok(())
}

#[laravel::test]
async fn the_rsvp_confirmation_shows_what_to_expect_as_plain_text(_app: Application) -> laravel::Result<()> {
    let event = EventDetails::new(&meetup_expecting(EXPECTATION).await?);

    let email = mail::render(RsvpConfirmationEmail {
        name: "Ada".into(),
        event,
    })?;

    assert!(
        email
            .text()
            .unwrap()
            .contains("What to expect: Bring a laptop if you've got one.")
    );
    assert!(!email.html().unwrap().contains("<p>Bring"));

    Ok(())
}

#[laravel::test]
async fn a_meetup_without_what_to_expect_or_coordinates_leaves_those_lines_out(
    _app: Application,
) -> laravel::Result<()> {
    let meetup = create!(Meetup::factory() { what_to_expect: None::<String>, latitude: None::<laravel::numeric::Decimal>, longitude: None::<laravel::numeric::Decimal> }).await?;

    let email = mail::render(MeetupAnnouncementEmail {
        event: EventDetails::new(&meetup),
    })?;

    let text = email.text().unwrap();
    assert!(!text.contains("What to expect"), "{text}");
    assert!(!text.contains("Get directions"), "{text}");
    assert!(text.contains("RSVP Now"));

    Ok(())
}

#[laravel::test]
async fn the_time_range_ends_at_the_end_time_and_is_one_time_without_one(_app: Application) -> laravel::Result<()> {
    let starts_at = LocalDateTime("2026-12-09T18:30:00".parse()?);
    let ranged =
        create!(Meetup::factory() { starts_at, ends_at: Some(LocalDateTime("2026-12-09T21:30:00".parse()?)) }).await?;
    let open_ended = create!(Meetup::factory() { starts_at, ends_at: None::<LocalDateTime> }).await?;

    assert_eq!(
        EventDetails::new(&ranged).when,
        "Wednesday, December 9, 2026 at 6:30pm – 9:30pm"
    );
    assert_eq!(
        EventDetails::new(&open_ended).when,
        "Wednesday, December 9, 2026 at 6:30pm"
    );

    Ok(())
}

// PreviewMailCommandTest

#[laravel::test]
async fn previewing_all_sends_every_email_to_the_first_member(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    Meetup::factory().create().await?;
    let mail = mail::fake();

    app.command("mail:preview all").await.assert_successful();

    mail.assert_sent_where::<RsvpConfirmationEmail>(|sent| sent.has_to(&user.email));
    mail.assert_sent_where::<MeetupAnnouncementEmail>(|sent| sent.has_to(&user.email));
    mail.assert_sent_where::<MeetupReminderEmail>(|sent| sent.has_to(&user.email) && sent.mailable().timing == "24h");
    mail.assert_sent_where::<MeetupReminderEmail>(|sent| sent.has_to(&user.email) && sent.mailable().timing == "1h");
    mail.assert_sent_where::<PostCommentEmail>(|sent| sent.has_to(&user.email));

    Ok(())
}

#[laravel::test]
async fn previewing_one_type_sends_only_that_email(app: Application) -> laravel::Result<()> {
    User::factory().create().await?;
    Meetup::factory().create().await?;
    let mail = mail::fake();

    app.command("mail:preview meetup-reminder-1h").await.assert_successful();

    mail.assert_sent_times::<MeetupReminderEmail>(1);
    mail.assert_sent_where::<MeetupReminderEmail>(|sent| sent.mailable().timing == "1h");
    mail.assert_not_sent::<MeetupAnnouncementEmail>();
    mail.assert_not_sent::<RsvpConfirmationEmail>();

    Ok(())
}

#[laravel::test]
async fn an_unknown_preview_type_fails(app: Application) {
    let mail = mail::fake();

    app.command("mail:preview nonexistent-type")
        .await
        .assert_failed()
        .assert_error_output_contains("Invalid type [nonexistent-type]");

    mail.assert_nothing_sent();
}

#[laravel::test]
async fn previewing_without_members_or_meetups_uses_sample_data(app: Application) {
    let mail = mail::fake();

    app.command("mail:preview meetup-announcement")
        .await
        .assert_successful();

    mail.assert_sent_where::<MeetupAnnouncementEmail>(|sent| {
        sent.subject().starts_with("New meetup: Capital Region Dev Meetup")
    });
}
