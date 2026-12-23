//! The PHP app's `app/Notifications`: each one queues its email, as the PHP classes do with
//! `ShouldQueue`. A guest who RSVPs has no account, so they're a [`Guest`], PHP's
//! `Notification::route('mail', $email)`.

use laravel::mail::Address;
use laravel::notification;
use laravel::notification::ReceivesMail;

use crate::mail::{
    EventDetails, MeetupAnnouncementEmail, MeetupReminderEmail, PostCommentEmail, RsvpConfirmationEmail,
    SkiTripSignupEmail,
};
use crate::models::{Meetup, Rsvp, User};

/// Someone with only an email address, such as a guest's RSVP.
#[derive(Clone, Debug)]
pub struct Guest {
    pub name: String,
    pub email: String,
}

impl ReceivesMail for Guest {
    fn mail_address(&self) -> Option<Address> {
        Some(Address::new(&self.email))
    }
}

pub struct RsvpConfirmation {
    pub rsvp: Rsvp,
    pub meetup: Meetup,
}

#[notification]
impl RsvpConfirmation {
    fn mail(&self, _user: &User) -> RsvpConfirmationEmail {
        self.email()
    }
}

#[notification]
impl RsvpConfirmation {
    fn mail(&self, _guest: &Guest) -> RsvpConfirmationEmail {
        self.email()
    }
}

impl RsvpConfirmation {
    fn email(&self) -> RsvpConfirmationEmail {
        RsvpConfirmationEmail {
            name: self.rsvp.name.clone(),
            event: EventDetails::new(&self.meetup),
        }
    }
}

pub struct MeetupAnnouncement {
    pub meetup: Meetup,
}

#[notification]
impl MeetupAnnouncement {
    fn mail(&self, _user: &User) -> MeetupAnnouncementEmail {
        MeetupAnnouncementEmail {
            event: EventDetails::new(&self.meetup),
        }
    }
}

pub struct MeetupReminder {
    pub meetup: Meetup,
    /// `"24h"` or `"1h"`.
    pub timing: String,
}

#[notification]
impl MeetupReminder {
    fn mail(&self, _user: &User) -> MeetupReminderEmail {
        MeetupReminderEmail {
            event: EventDetails::new(&self.meetup),
            timing: self.timing.clone(),
        }
    }
}

/// A new comment on the member's post, or a reply to their comment.
pub struct PostCommented {
    pub email: PostCommentEmail,
}

#[notification]
impl PostCommented {
    fn mail(&self, _user: &User) -> PostCommentEmail {
        self.email.clone()
    }
}

/// Someone signed up for the ski trip, or changed their answers.
pub struct SkiTripSignedUp {
    pub email: SkiTripSignupEmail,
}

#[notification]
impl SkiTripSignedUp {
    fn mail(&self, _guest: &Guest) -> SkiTripSignupEmail {
        self.email.clone()
    }
}
