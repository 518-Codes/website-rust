use laravel::config::filesystems::DiskConfig;
use laravel::model::{BelongsToMany, MorphTo, MorphType, model, morph};
use laravel::storage;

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

impl Image {
    /// The image's URL, as the PHP app's `Storage::url($image->path)` gives it on the default disk
    /// (`FILESYSTEM_DISK`). PHP's private `local` disk has no URL of its own, so Laravel answers
    /// `/storage/{path}`, which the web server serves from the `public` disk; a Laravel Cloud
    /// bucket, an S3 disk, or the `public` disk gives its own public URL.
    pub async fn url(&self) -> laravel::Result<String> {
        let filesystems = &laravel::config().filesystems;
        match filesystems.disks.get(&filesystems.default) {
            Some(DiskConfig::Local(disk)) if !disk.public => {
                let path = format!("/storage/{}", self.path);
                Ok(path.replacen("/storage/public/", "/storage/", 1))
            }
            _ => storage::url(&self.path).await,
        }
    }
}
