//! The emails the site sends, ported from the PHP app's notification `toMail` methods. Their views
//! are in resources/views/mail, on top of the dark theme in resources/views/vendor/laravel/mail.

use laravel::mail::{Mailable, Message};
use laravel::url;
use laravel::view::{data, view};
use serde::Serialize;

use crate::models::{Answer, Meetup, SkiTrip};

/// What every email about a meetup shows: PHP's `$timeRange`, `$mapsUrl`, and `plainWhatToExpect()`.
#[derive(Clone, Debug, Serialize)]
pub struct EventDetails {
    pub title: String,
    pub when: String,
    pub location: String,
    pub directions_url: Option<String>,
    pub what_to_expect: Option<String>,
    pub url: String,
}

impl EventDetails {
    pub fn new(meetup: &Meetup) -> Self {
        let when = match meetup.ends_at {
            Some(ends_at) => format!("{} – {}", meetup.starts_at.format(DATE), ends_at.format("%-I:%M%P")),
            None => meetup.starts_at.format(DATE),
        };
        // PHP's truthiness check: a missing or zero coordinate has no map link.
        let coordinates = meetup
            .latitude_f64()
            .zip(meetup.longitude_f64())
            .filter(|(latitude, longitude)| *latitude != 0.0 && *longitude != 0.0);

        Self {
            title: meetup.title.clone(),
            when,
            location: meetup.location.clone(),
            directions_url: coordinates
                .map(|(latitude, longitude)| format!("https://www.google.com/maps?q={latitude},{longitude}")),
            what_to_expect: meetup
                .what_to_expect
                .as_ref()
                .filter(|html| !html.is_empty())
                .map(|_| meetup.plain_what_to_expect()),
            url: url::to(&format!("/events/{}", meetup.slug)),
        }
    }

    /// The meetup `mail:preview` uses when the database has none.
    pub fn sample() -> Self {
        Self {
            title: "Capital Region Dev Meetup — June 2026".into(),
            when: "Tomorrow at 6:30pm – 9:00pm".into(),
            location: "Albany Capital Center, 55 Eagle St, Albany, NY".into(),
            directions_url: None,
            what_to_expect: None,
            url: url::to("/events/capital-region-dev-meetup-june-2026"),
        }
    }
}

/// PHP's `l, F j, Y \a\t g:ia`.
const DATE: &str = "%A, %B %-d, %Y at %-I:%M%P";

/// Sent to whoever RSVPs, the member or the guest.
#[derive(Clone, Debug)]
pub struct RsvpConfirmationEmail {
    pub name: String,
    pub event: EventDetails,
}

impl Mailable for RsvpConfirmationEmail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .subject(format!("You're registered for {}!", self.event.title))
            .view(view(
                "mail.rsvp-confirmation",
                data! { name => self.name, event => self.event },
            )))
    }
}

/// Sent to every member who wants announcements when a meetup is published.
#[derive(Clone, Debug)]
pub struct MeetupAnnouncementEmail {
    pub event: EventDetails,
}

impl Mailable for MeetupAnnouncementEmail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .subject(format!("New meetup: {}", self.event.title))
            .view(view("mail.meetup-announcement", data! { event => self.event })))
    }
}

/// Sent a day, or an hour, before a meetup to the members who RSVPed.
#[derive(Clone, Debug)]
pub struct MeetupReminderEmail {
    pub event: EventDetails,
    pub timing: String,
}

impl MeetupReminderEmail {
    /// PHP's `$when`.
    pub fn when(&self) -> &'static str {
        if self.timing == "24h" {
            "tomorrow"
        } else {
            "in one hour"
        }
    }
}

impl Mailable for MeetupReminderEmail {
    fn build(&self) -> laravel::Result<Message> {
        let when = self.when();

        Ok(Message::new()
            .subject(format!("Reminder: {} is {when}", self.event.title))
            .view(view("mail.meetup-reminder", data! { event => self.event, when })))
    }
}

/// The link that confirms a member's email address, which writing posts and comments needs.
#[derive(Clone, Debug)]
pub struct VerifyEmail {
    pub name: String,
    pub url: String,
    pub minutes: i64,
}

impl Mailable for VerifyEmail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new().subject("Verify your email address").view(view(
            "mail.verify-email",
            data! { name => self.name, url => self.url, minutes => self.minutes },
        )))
    }
}

/// Tells a post's author about a new comment, or a comment's author about a reply to it.
#[derive(Clone, Debug, Serialize)]
pub struct PostCommentEmail {
    pub commenter: String,
    pub post_title: String,
    /// The comment as plain text, cut short.
    pub excerpt: String,
    pub is_reply: bool,
    pub url: String,
    pub preferences_url: String,
}

impl PostCommentEmail {
    /// The email `mail:preview` sends.
    pub fn sample() -> Self {
        Self {
            commenter: "Grace Hopper".into(),
            post_title: "Shipping a Rust web app on Laravel Cloud".into(),
            excerpt: "Great write-up! How long did the first cold build take on Cloud?".into(),
            is_reply: false,
            url: url::to("/posts/shipping-a-rust-web-app-on-laravel-cloud#comments"),
            preferences_url: url::to("/members"),
        }
    }
}

impl Mailable for PostCommentEmail {
    fn build(&self) -> laravel::Result<Message> {
        let subject = if self.is_reply {
            format!("{} replied to your comment on \"{}\"", self.commenter, self.post_title)
        } else {
            format!("{} commented on \"{}\"", self.commenter, self.post_title)
        };

        Ok(Message::new()
            .subject(subject)
            .view(view("mail.post-comment", data! { comment => self })))
    }
}

/// Sent to whoever signs up for the ski trip, and again when they change their answers.
#[derive(Clone, Debug)]
pub struct SkiTripSignupEmail {
    pub name: String,
    /// The trip page's banner message.
    pub status: String,
    pub answers: Vec<Answer>,
}

impl Mailable for SkiTripSignupEmail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .subject("You're signed up for the Gore Mountain ski day trip")
            .view(view(
                "mail.ski-trip-signup",
                data! {
                    name => self.name,
                    status => self.status,
                    answers => self.answers,
                    url => url::to(SkiTrip::PATH),
                },
            )))
    }
}
