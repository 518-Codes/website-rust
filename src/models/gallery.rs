use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::civil;

use super::{LocalDateTime, Meetup};
use crate::services::images;

/// A set of gallery photos, usually from one meetup. Deleting an album keeps its photos.
#[model(table = "rust_gallery_albums")]
pub struct GalleryAlbum {
    pub id: u64,
    pub title: String,
    pub slug: String,
    pub description: Option<String>,
    pub meetup_id: Option<u64>,
    /// The photo that stands for the album; see [`GalleryAlbum::cover`].
    pub cover_photo_id: Option<u64>,
    #[default]
    pub sort_order: i32,
    #[default]
    pub published: bool,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to]
    pub meetup: BelongsTo<Option<Meetup>>,
    #[has_many(foreign_key = "album_id")]
    pub photos: HasMany<GalleryPhoto>,
    #[has_many(foreign_key = "album_id", filter = GalleryPhoto::published.eq(true))]
    pub published_photos: HasMany<GalleryPhoto>,
}

impl GalleryAlbum {
    pub fn is_visible() -> Condition {
        GalleryAlbum::published.eq(true)
    }

    /// The chosen cover if it's among the album's published `photos` (in their gallery order),
    /// else the first of them.
    pub fn cover<'a>(&self, photos: &'a [GalleryPhoto]) -> Option<&'a GalleryPhoto> {
        photos
            .iter()
            .find(|photo| Some(photo.id) == self.cover_photo_id)
            .or(photos.first())
    }
}

/// A photo in the public gallery. Its files live on the `public` disk (the bucket on Cloud) under
/// `gallery/`: the photo itself, and a smaller thumbnail for the grid.
#[model(table = "rust_gallery_photos")]
pub struct GalleryPhoto {
    pub id: u64,
    pub album_id: Option<u64>,
    pub meetup_id: Option<u64>,
    pub path: String,
    pub thumbnail_path: String,
    #[default]
    pub width: u32,
    #[default]
    pub height: u32,
    pub alt: String,
    pub caption: Option<String>,
    pub taken_on: Option<civil::Date>,
    #[default]
    pub sort_order: i32,
    #[default]
    pub published: bool,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to]
    pub album: BelongsTo<Option<GalleryAlbum>>,
    #[belongs_to]
    pub meetup: BelongsTo<Option<Meetup>>,
}

/// The files of a photo just stored.
pub struct StoredPhoto {
    pub path: String,
    pub thumbnail_path: String,
    pub width: u32,
    pub height: u32,
}

impl GalleryPhoto {
    pub const DISK: &'static str = "public";
    pub const DIRECTORY: &'static str = "gallery";

    const MAX_WIDTH: u32 = 2400;
    const THUMBNAIL_WIDTH: u32 = 640;

    /// Photos anyone may see: published, and in a published album if they're in one.
    pub fn is_visible() -> Condition {
        GalleryPhoto::published.eq(true)
            & (GalleryPhoto::album_id.is_null() | GalleryPhoto::album.exists_where(GalleryAlbum::is_visible()))
    }

    /// Stores an upload, decoded and encoded again so it has no metadata, with its thumbnail.
    /// `None` when the bytes aren't an image the server can read.
    pub async fn store_files(bytes: &[u8]) -> laravel::Result<Option<StoredPhoto>> {
        let Some(mut encoded) = images::reencode_all(bytes, &[Self::MAX_WIDTH, Self::THUMBNAIL_WIDTH]) else {
            return Ok(None);
        };
        let (Some(thumbnail), Some(photo)) = (encoded.pop(), encoded.pop()) else {
            return Ok(None);
        };

        let name = laravel::str::random(32).to_lowercase();
        let path = format!("{}/{name}.{}", Self::DIRECTORY, photo.extension);
        let thumbnail_path = format!("{}/thumbs/{name}.{}", Self::DIRECTORY, thumbnail.extension);
        let disk = laravel::storage::disk(Self::DISK)?;
        disk.put(&path, photo.bytes).await?;
        disk.put(&thumbnail_path, thumbnail.bytes).await?;

        Ok(Some(StoredPhoto {
            path,
            thumbnail_path,
            width: photo.width,
            height: photo.height,
        }))
    }

    /// Deletes the row, then its files.
    pub async fn delete_with_files(self) -> laravel::Result<()> {
        let (path, thumbnail_path) = (self.path.clone(), self.thumbnail_path.clone());
        self.delete().await?;

        let disk = laravel::storage::disk(Self::DISK)?;
        disk.delete(&path).await?;
        disk.delete(&thumbnail_path).await
    }

    pub async fn url(&self) -> laravel::Result<String> {
        laravel::storage::disk(Self::DISK)?.url(&self.path).await
    }

    pub async fn thumbnail_url(&self) -> laravel::Result<String> {
        laravel::storage::disk(Self::DISK)?.url(&self.thumbnail_path).await
    }
}

#[factory(GalleryAlbum)]
pub struct GalleryAlbumFactory;

impl GalleryAlbumFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<GalleryAlbum> {
        let title = fake.sentence();
        let slug = format!("{}-{}", title.slug(), fake.unique().number(1..1_000_000));

        create!(GalleryAlbum {
            title,
            slug,
            published: true
        })
    }

    pub fn draft(self) -> Self {
        self.state(|album, _| album.published(false))
    }
}

#[factory(GalleryPhoto)]
pub struct GalleryPhotoFactory;

impl GalleryPhotoFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<GalleryPhoto> {
        let name = fake.unique().number(1..1_000_000);

        create!(GalleryPhoto {
            path: format!("gallery/{name}.jpg"),
            thumbnail_path: format!("gallery/thumbs/{name}.jpg"),
            width: 1600u32,
            height: 1066u32,
            alt: fake.sentence(),
            published: true,
        })
    }

    pub fn draft(self) -> Self {
        self.state(|photo, _| photo.published(false))
    }
}
