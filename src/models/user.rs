use laravel::auth::{Authenticatable, RememberToken};
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::model::{BelongsToMany, Faker, HasMany, IntoCreate, MorphMany, create, factory, model};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use super::{Experience, LocalDateTime, PersonalAccessToken, Project, Rsvp, Skill};

/// A member of the site. Admins (`is_admin`) can open the admin panel.
///
/// The fields follow the PHP app's `users` table column for column. Users log in with their email
/// and their existing bcrypt (`$2y$`) password hash from the PHP app.
#[model(morph = "App\\Models\\User")]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub username: Option<String>,
    #[default]
    pub is_admin: bool,
    pub headline: Option<String>,
    pub bio: Option<String>,
    pub company: Option<String>,
    pub avatar_path: Option<String>,
    pub website_url: Option<String>,
    pub github_url: Option<String>,
    pub twitter_url: Option<String>,
    pub linkedin_url: Option<String>,
    /// NULL for members who never saved their preferences; read it with
    /// [`User::notification_preferences`].
    #[serde(skip)]
    #[column("notification_preferences")]
    pub stored_notification_preferences: Option<NotificationPreferences>,
    pub email: String,
    pub email_verified_at: Option<LocalDateTime>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to_many]
    pub skills: BelongsToMany<Skill>,
    #[has_many]
    pub experiences: HasMany<Experience>,
    #[has_many]
    pub projects: HasMany<Project>,
    #[has_many]
    pub rsvps: HasMany<Rsvp>,
    #[morph_many(PersonalAccessToken::tokenable)]
    pub tokens: MorphMany<PersonalAccessToken>,
}

impl User {
    /// The member's preferences, with the PHP app's defaults for a member who never saved any.
    pub fn notification_preferences(&self) -> NotificationPreferences {
        self.stored_notification_preferences.clone().unwrap_or_default()
    }
}

/// The JSON in `users.notification_preferences`, with the PHP app's
/// `NotificationPreferencesCast` defaults for missing keys.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
#[serde(default)]
pub struct NotificationPreferences {
    pub rsvp_confirmation: bool,
    pub announcements: bool,
    pub reminders_enabled: bool,
    /// `"24h"` and `"1h"`.
    pub reminder_timing: Vec<String>,
}

impl Default for NotificationPreferences {
    fn default() -> Self {
        Self {
            rsvp_confirmation: true,
            announcements: true,
            reminders_enabled: true,
            reminder_timing: vec!["24h".into(), "1h".into()],
        }
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        let name = fake.name();
        let username = format!("{}{}", name.slug(), fake.unique().number(1..10_000));

        create!(User {
            name,
            username,
            email: fake.unique().email(),
            email_verified_at: LocalDateTime::now(),
            password: "password",
            remember_token: fake.alphanumeric(10),
        })
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.is_admin(true))
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<LocalDateTime>))
    }
}
