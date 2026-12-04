use laravel::console::{Console, command};
use laravel::model::update;
use laravel::notification;
use laravel::time::ToSpan;

use crate::models::{LocalDateTime, Meetup, Rsvp};
use crate::notifications::MeetupReminder;

/// Send meetup reminder notifications to opted-in attendees.
#[command("notifications:send-reminders")]
pub async fn send_meetup_reminders(
    /// Either 24h or 1h.
    #[arg(long, default_value = "24h")]
    timing: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let (from, to) = match timing.as_str() {
        "24h" => ((23 * 60 + 45).minutes(), (24 * 60 + 15).minutes()),
        "1h" => (45.minutes(), 75.minutes()),
        _ => {
            console.error(format!("Invalid timing: {timing}"));

            return Ok(1);
        }
    };
    let now = laravel::now();
    let window_start = LocalDateTime::from(now.checked_add(from)?);
    let window_end = LocalDateTime::from(now.checked_add(to)?);

    let meetups = Meetup::query()
        .filter(Meetup::is_published() & Meetup::starts_at.ge(window_start) & Meetup::starts_at.le(window_end))
        .order_by(Meetup::id)
        .get()
        .await?;

    for meetup in meetups {
        remind(&meetup, &timing).await?;
    }

    Ok(0)
}

/// Reminds each member who RSVPed and hasn't been reminded, once however many times they RSVPed.
async fn remind(meetup: &Meetup, timing: &str) -> laravel::Result<()> {
    let rsvps = Rsvp::query()
        .filter(Rsvp::meetup_id.eq(meetup.id) & Rsvp::user_id.is_not_null())
        .with(Rsvp::user)
        .order_by(Rsvp::id)
        .get()
        .await?;
    let mut reminded = Vec::new();

    for mut rsvp in rsvps {
        let already_sent = match timing {
            "24h" => rsvp.reminder_24h_sent_at.is_some(),
            _ => rsvp.reminder_1h_sent_at.is_some(),
        };
        let Some(user) = (*rsvp.user).as_ref().filter(|_| !already_sent).cloned() else {
            continue;
        };
        let preferences = user.notification_preferences();
        let wants_it = preferences.reminders_enabled && preferences.reminder_timing.iter().any(|when| when == timing);
        if !wants_it || reminded.contains(&user.id) {
            continue;
        }
        reminded.push(user.id);

        let reminder = MeetupReminder {
            meetup: meetup.clone(),
            timing: timing.to_owned(),
        };
        notification::to(&user).queue(reminder).await?;

        let sent_at = LocalDateTime::now();
        match timing {
            "24h" => {
                update!(rsvp {
                    reminder_24h_sent_at: Some(sent_at),
                    updated_at: sent_at
                })
                .await?
            }
            _ => {
                update!(rsvp {
                    reminder_1h_sent_at: Some(sent_at),
                    updated_at: sent_at
                })
                .await?
            }
        };
    }

    Ok(())
}
