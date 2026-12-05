use laravel::console::{Console, command};
use laravel::mail::{self, Address, Mailable};

use crate::mail::{
    EventDetails, MeetupAnnouncementEmail, MeetupReminderEmail, PostCommentEmail, RsvpConfirmationEmail,
};
use crate::models::{Meetup, User};

const TYPES: [&str; 5] = [
    "rsvp-confirmation",
    "meetup-announcement",
    "meetup-reminder-24h",
    "meetup-reminder-1h",
    "post-comment",
];

/// Send preview emails for one or all notification types.
#[command("mail:preview")]
pub async fn preview_mail(
    /// rsvp-confirmation|meetup-announcement|meetup-reminder-24h|meetup-reminder-1h|post-comment|all
    #[arg(default_value = "all")]
    kind: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let kinds: Vec<&str> = match kind.as_str() {
        "all" => TYPES.to_vec(),
        kind if TYPES.contains(&kind) => vec![kind],
        _ => {
            console.error(format!(
                "Invalid type [{kind}]. Valid options: all, {}",
                TYPES.join(", ")
            ));

            return Ok(1);
        }
    };

    let recipient = recipient().await?;
    let event = match Meetup::query().order_by(Meetup::id).first().await? {
        Some(meetup) => EventDetails::new(&meetup),
        None => EventDetails::sample(),
    };

    for kind in kinds {
        match kind {
            "rsvp-confirmation" => {
                let email = RsvpConfirmationEmail {
                    name: recipient.name().unwrap_or_default().to_owned(),
                    event: event.clone(),
                };
                send(&recipient, email).await?;
            }
            "meetup-announcement" => send(&recipient, MeetupAnnouncementEmail { event: event.clone() }).await?,
            "post-comment" => send(&recipient, PostCommentEmail::sample()).await?,
            timing => {
                let timing = timing.trim_start_matches("meetup-reminder-");
                let email = MeetupReminderEmail {
                    event: event.clone(),
                    timing: timing.to_owned(),
                };
                send(&recipient, email).await?;
            }
        }

        console.line(format!("  ✓ {kind}"));
    }

    console.info(format!("Preview email(s) sent to: {}", recipient.email()));

    Ok(0)
}

async fn send(recipient: &Address, email: impl Mailable) -> laravel::Result<()> {
    mail::to(recipient.clone()).send(email).await?;

    Ok(())
}

/// The first member, or the app's own sender address when there are none.
async fn recipient() -> laravel::Result<Address> {
    if let Some(user) = User::query().order_by(User::id).first().await? {
        return Ok(Address::new(&user.email).with_name(&user.name));
    }

    let config = laravel::config();
    let name = format!("{} Preview", config.app.name);

    Ok(Address::new(config.mail.from.email()).with_name(name))
}
