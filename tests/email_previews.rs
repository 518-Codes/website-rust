//! Renders the notification emails from the compatibility fixture into HTML files, for the "after"
//! side of the email screenshots (scripts/screenshots/capture.sh). It makes the same changes in
//! the same order as scripts/screenshots/emails.php does on the PHP side, so both render the same
//! data. It does nothing unless `COMPAT_EMAIL_DIR` names the output directory.

use app::mail::{MeetupAnnouncementEmail, MeetupReminderEmail, RsvpConfirmationEmail};
use app::models::{Meetup, MeetupStatus, Rsvp, User};
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

fn fixture_app() -> Application {
    let url = std::env::var("COMPAT_DATABASE_URL").unwrap_or_default();
    app::testing::compat().with_env("DATABASE_URL", url).create()
}

fn save(directory: &str, slug: &str, subject: &str, html: Option<&str>, text: Option<&str>) -> laravel::Result<()> {
    std::fs::write(format!("{directory}/{slug}.html"), html.unwrap_or_default())?;
    std::fs::write(format!("{directory}/{slug}.txt"), text.unwrap_or_default())?;
    std::fs::write(format!("{directory}/{slug}.subject"), subject)?;

    Ok(())
}

#[laravel::test(app = fixture_app)]
async fn render_the_emails(app: Application) -> laravel::Result<()> {
    let (Ok(directory), Ok(now)) = (std::env::var("COMPAT_EMAIL_DIR"), std::env::var("COMPAT_FIXTURE_EPOCH")) else {
        return Ok(());
    };
    std::fs::create_dir_all(&directory)?;
    app.travel_to(laravel::time::Timestamp::from_second(now.parse()?)?);
    let mail = mail::fake();
    let meetup = async |slug: &str| Meetup::first_where(Meetup::slug.eq(slug)).await.map(Option::unwrap);

    let mut build = meetup("rust-build-night").await?;
    update!(build {
        what_to_expect: Some("<p>Bring a laptop if you&#039;ve got one.</p><ul><li>Pizza and drinks</li></ul>")
    })
    .await?;
    create!(Rsvp {
        meetup_id: build.id,
        name: "Katherine Johnson",
        email: "katherine@example.com"
    })
    .await?;
    let email = &mail.queued::<RsvpConfirmationEmail>()[0];
    save(
        &directory,
        "email-rsvp-guest",
        email.subject(),
        email.html(),
        email.text(),
    )?;

    let barbara = User::first_where(User::email.eq("barbara@518.codes")).await?.unwrap();
    create!(Rsvp {
        meetup_id: build.id,
        user_id: barbara.id,
        name: barbara.name.clone(),
        email: barbara.email.clone()
    })
    .await?;
    let email = &mail.queued::<RsvpConfirmationEmail>()[1];
    save(
        &directory,
        "email-rsvp-member",
        email.subject(),
        email.html(),
        email.text(),
    )?;

    let mut draft = meetup("draft-spring-workshop-series").await?;
    update!(draft {
        what_to_expect: Some("<p>Hands-on exercises, &amp; snacks.</p>")
    })
    .await?;
    update!(draft {
        status: MeetupStatus::Published
    })
    .await?;
    let email = &mail.queued::<MeetupAnnouncementEmail>()[0];
    save(
        &directory,
        "email-announcement",
        email.subject(),
        email.html(),
        email.text(),
    )?;

    let happy_hour = meetup("wednesday-happy-hour").await?;
    for (timing, ahead) in [("24h", 24.hours()), ("1h", 1.hours())] {
        app.travel_to(happy_hour.starts_at.zoned().checked_sub(ahead)?.timestamp());
        app.command(&format!("notifications:send-reminders --timing={timing}"))
            .await
            .assert_successful();
        let reminders = mail.queued::<MeetupReminderEmail>();
        let reminder = reminders.iter().find(|sent| sent.mailable().timing == timing).unwrap();
        let email = &reminder;
        save(
            &directory,
            &format!("email-reminder-{timing}"),
            email.subject(),
            email.html(),
            email.text(),
        )?;
    }

    Ok(())
}
