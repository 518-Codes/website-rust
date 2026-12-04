//! The parts of a member's profile: skills, work experience, and projects.

use laravel::model::{BelongsTo, BelongsToMany, model};

use super::{LocalDateTime, User};

#[model]
pub struct Skill {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to_many]
    pub users: BelongsToMany<User>,
}

/// A job on a member's profile. Profiles list them by `start_year`, newest first.
#[model]
pub struct Experience {
    pub id: u64,
    pub user_id: u64,
    pub title: String,
    pub company: String,
    pub start_year: u16,
    pub end_year: Option<u16>,
    pub description: Option<String>,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[model]
pub struct Project {
    pub id: u64,
    pub user_id: u64,
    pub title: String,
    pub url: Option<String>,
    pub description: Option<String>,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to]
    pub user: BelongsTo<User>,
}
