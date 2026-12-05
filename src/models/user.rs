use laravel::auth::{Authenticatable, RememberToken, policy};
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{BelongsToMany, Faker, HasMany, IntoCreate, MorphMany, create, factory, model};
use laravel::notification::ReceivesMail;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use super::{CommentEmailOptOut, Experience, LocalDateTime, PersonalAccessToken, Post, Project, Rsvp, Skill};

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
    #[has_many]
    pub posts: HasMany<Post>,
    #[morph_many(PersonalAccessToken::tokenable)]
    pub tokens: MorphMany<PersonalAccessToken>,
}

impl User {
    /// Where avatars are stored: the `public` disk, which is the bucket on Laravel Cloud, in the
    /// directory the PHP app used.
    pub const AVATAR_DISK: &'static str = "public";
    pub const AVATAR_DIRECTORY: &'static str = "avatars";

    /// The member's preferences, with the PHP app's defaults for a member who never saved any.
    pub fn notification_preferences(&self) -> NotificationPreferences {
        self.stored_notification_preferences.clone().unwrap_or_default()
    }

    /// The URL of the member's avatar, as the PHP views build it with `Storage::url`: from the
    /// default disk (the Laravel Cloud bucket in production, which is also the `public` disk), or
    /// from the `public` disk, where new uploads go, when the default disk has no public URL, as
    /// the `local` disk has none. It doesn't check that the file exists.
    pub async fn avatar_url(&self) -> laravel::Result<Option<String>> {
        let Some(path) = self.avatar_path.as_deref() else {
            return Ok(None);
        };

        match laravel::storage::default_disk()?.url(path).await {
            Ok(url) => Ok(Some(url)),
            Err(_) => Ok(Some(laravel::storage::disk(Self::AVATAR_DISK)?.url(path).await?)),
        }
    }

    /// Whether the member confirmed their email, which writing posts and comments needs.
    pub fn has_verified_email(&self) -> bool {
        self.email_verified_at.is_some()
    }

    /// Whether the member wants emails about comments on their posts and replies to their comments.
    pub async fn wants_comment_emails(&self) -> laravel::Result<bool> {
        Ok(!CommentEmailOptOut::query()
            .filter(CommentEmailOptOut::user_id.eq(self.id))
            .exists()
            .await?)
    }

    pub async fn set_comment_emails(&self, wanted: bool) -> laravel::Result<()> {
        if wanted {
            CommentEmailOptOut::query()
                .filter(CommentEmailOptOut::user_id.eq(self.id))
                .delete()
                .await?;
        } else if self.wants_comment_emails().await? {
            create!(CommentEmailOptOut {
                user_id: self.id,
                created_at: LocalDateTime::now()
            })
            .await?;
        }
        Ok(())
    }

    /// The letters in the member's avatar when they have no photo: the first letter of the name and
    /// of the character after its first space, as the PHP views build them.
    pub fn initials(&self) -> String {
        let first = self.name.chars().next();
        let second = self.name.split_once(' ').and_then(|(_, rest)| rest.chars().next());

        first.into_iter().chain(second).flat_map(char::to_uppercase).collect()
    }
}

impl ReceivesMail for User {
    fn mail_address(&self) -> Option<Address> {
        Some(Address::new(&self.email).with_name(&self.name))
    }
}

/// Only a member can change their own profile.
pub struct UserPolicy;

#[policy]
impl UserPolicy {
    pub fn update(user: &User, member: &User) -> bool {
        user.id == member.id
    }
}

/// The JSON in `users.notification_preferences`. Reads fall back to the PHP app's
/// `NotificationPreferencesCast` defaults for a missing or unusable key, or for JSON that isn't an
/// object, instead of failing to load the member.
#[derive(Clone, Debug, PartialEq, Serialize, db::Json)]
pub struct NotificationPreferences {
    pub rsvp_confirmation: bool,
    pub announcements: bool,
    pub reminders_enabled: bool,
    /// `"24h"` and `"1h"`.
    pub reminder_timing: Vec<String>,
}

impl<'de> Deserialize<'de> for NotificationPreferences {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let stored = serde_json::Value::deserialize(deserializer)?;
        let default = Self::default();
        let flag = |key: &str, default: bool| stored.get(key).and_then(|value| value.as_bool()).unwrap_or(default);

        Ok(Self {
            rsvp_confirmation: flag("rsvp_confirmation", default.rsvp_confirmation),
            announcements: flag("announcements", default.announcements),
            reminders_enabled: flag("reminders_enabled", default.reminders_enabled),
            reminder_timing: stored
                .get("reminder_timing")
                .and_then(|value| serde_json::from_value(value.clone()).ok())
                .unwrap_or(default.reminder_timing),
        })
    }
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

/// Who may use the admin panel, as the PHP app's `User::canAccessPanel` decided.
pub struct AdminPolicy;

#[policy]
impl AdminPolicy {
    pub fn access_panel(user: &User) -> bool {
        user.is_admin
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
