use laravel::model::{BelongsToMany, MorphTo, MorphType, model, morph};

use super::{LocalDateTime, Meetup};

#[model]
pub struct Tag {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to_many]
    pub meetups: BelongsToMany<Meetup>,
}

/// The models an [`Image`] can belong to, stored in `imageable_type` by their PHP class names.
#[morph]
pub enum Imageable {
    Meetup(Meetup),
}

/// A photo attached to a model, such as a meetup's gallery. `path` is relative to the public disk.
#[model]
pub struct Image {
    pub id: u64,
    pub imageable_type: MorphType<Imageable>,
    pub imageable_id: u64,
    pub path: String,
    pub alt: Option<String>,
    #[default]
    pub order: u32,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[morph_to]
    pub imageable: MorphTo<Imageable>,
}
