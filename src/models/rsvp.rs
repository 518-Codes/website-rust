use laravel::model::{BelongsTo, model};

use super::{LocalDateTime, Meetup, User};

/// A guest's or member's RSVP to a meetup. `user_id` is set when the email belongs to a member.
/// An email RSVPs to a meetup at most once.
#[model]
pub struct Rsvp {
    pub id: u64,
    pub meetup_id: u64,
    pub user_id: Option<u64>,
    pub name: String,
    pub email: String,
    pub reminder_24h_sent_at: Option<LocalDateTime>,
    pub reminder_1h_sent_at: Option<LocalDateTime>,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to]
    pub meetup: BelongsTo<Meetup>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}
