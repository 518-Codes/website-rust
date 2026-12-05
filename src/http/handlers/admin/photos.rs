//! The gallery's photos: the list, saving several uploaded at once, and editing or deleting one. The
//! browser has already sent the files to the bucket (see `photo_uploads`), so saving checks what
//! arrived and attaches it.

use std::collections::{HashMap, HashSet};

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil;
use laravel::validation::InvalidInput;
use serde::Serialize;

use super::albums::{album_options, meetup_options};
use super::table::TableQuery;
use crate::models::{AdminPolicy, GalleryAlbum, GalleryPhoto, Meetup, PendingUpload, Rejection, UploadKind, User};

#[derive(Serialize)]
struct PhotoRow {
    id: u64,
    thumbnail_url: Option<String>,
    alt: String,
    album: Option<String>,
    meetup: Option<String>,
    taken_on: Option<String>,
    sort_order: i32,
    published: bool,
}

pub async fn index(Query(query): Query<TableQuery>) -> laravel::Result<Page> {
    let mut photos = GalleryPhoto::query().with((GalleryPhoto::album, GalleryPhoto::meetup));
    if let Some(search) = query.search() {
        photos = photos.filter(GalleryPhoto::alt.contains(search) | GalleryPhoto::caption.contains(search));
    }
    let sort = query.sort(&["alt", "taken_on", "sort_order"]);
    photos = match sort {
        Some(("alt", desc)) => photos.order_by(if desc {
            GalleryPhoto::alt.desc()
        } else {
            GalleryPhoto::alt.asc()
        }),
        Some(("taken_on", desc)) => photos.order_by(if desc {
            GalleryPhoto::taken_on.desc()
        } else {
            GalleryPhoto::taken_on.asc()
        }),
        _ => photos
            .order_by(GalleryPhoto::album_id)
            .order_by(GalleryPhoto::sort_order),
    };
    let photos = photos
        .order_by(GalleryPhoto::id)
        .paginate(query.per_page())
        .await?
        .with_query_string();

    let mut thumbnails = HashMap::new();
    for photo in photos.items() {
        thumbnails.insert(photo.id, photo.thumbnail_url().await.ok());
    }
    let reorderable = sort.is_none() && query.search().is_none();
    let photos = photos.map(|photo| PhotoRow {
        id: photo.id,
        thumbnail_url: thumbnails.remove(&photo.id).flatten(),
        alt: photo.alt.clone(),
        album: photo.album.as_ref().map(|album| album.title.clone()),
        meetup: photo.meetup.as_ref().map(|meetup| meetup.title.clone()),
        taken_on: photo.taken_on.map(date),
        sort_order: photo.sort_order,
        published: photo.published,
    });

    Ok(inertia::render(
        "admin/photos/Index",
        props! { photos, table => query, reorderable },
    ))
}

#[laravel::query]
pub struct NewPhotoQuery {
    album: Option<u64>,
}

pub async fn create(Query(query): Query<NewPhotoQuery>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/photos/Create",
        props! { albums => album_options().await?, meetups => meetup_options().await?, album_id => query.album },
    ))
}

pub async fn store(
    Authenticated(admin): Authenticated<User>,
    Valid(form): Valid<PhotoUpload>,
) -> laravel::Result<Redirect> {
    let uploads = verified(admin.id, &form.photos).await?;

    db::transaction(async |_| {
        let mut sort_order = next_sort_order(form.album_id).await?;
        for ((photo, thumbnail), upload) in uploads.into_iter().zip(&form.photos) {
            create!(GalleryPhoto {
                album_id: form.album_id,
                meetup_id: form.meetup_id,
                path: &upload.path,
                thumbnail_path: &upload.thumbnail_path,
                width: upload.width,
                height: upload.height,
                alt: &upload.alt,
                caption: upload.caption.clone(),
                taken_on: form.taken_on,
                sort_order,
                published: form.published,
            })
            .await?;
            photo.delete().await?;
            thumbnail.delete().await?;
            sort_order += 1;
        }

        Ok(())
    })
    .await?;

    let count = form.photos.len();
    inertia::flash(
        "toast",
        format!("Uploaded {count} photo{}", if count == 1 { "" } else { "s" }),
    )?;
    Ok(match form.album_id {
        Some(album) => Redirect::to(format!("/admin/albums/{album}/edit")),
        None => redirect!(index),
    })
}

/// Every photo's two uploads, checked, or an error for each photo that has a bad one. A photo with
/// a bad upload has both of its files deleted, so the browser sends that photo again.
async fn verified(admin: u64, photos: &[UploadedPhoto]) -> laravel::Result<Vec<(PendingUpload, PendingUpload)>> {
    let mut seen = HashSet::new();
    let mut errors = InvalidInput::new();
    let mut verified = Vec::with_capacity(photos.len());

    for (position, photo) in photos.iter().enumerate() {
        let field = format!("photos.{position}.path");
        if !seen.insert(&photo.path) || !seen.insert(&photo.thumbnail_path) {
            errors.add(field, "Each upload can be used for one photo only.");
            continue;
        }
        match verify_pair(admin, photo).await? {
            Ok(pair) => verified.push(pair),
            Err(rejection) => {
                errors.add(field, rejection.message());
            }
        }
    }

    if errors.is_empty() {
        Ok(verified)
    } else {
        Err(errors.into())
    }
}

async fn verify_pair(
    admin: u64,
    photo: &UploadedPhoto,
) -> laravel::Result<Result<(PendingUpload, PendingUpload), Rejection>> {
    let original = match PendingUpload::verify(admin, UploadKind::GalleryPhoto, &photo.path).await? {
        Ok(original) => original,
        Err(rejection) => {
            PendingUpload::discard_issued(admin, &photo.thumbnail_path).await?;

            return Ok(Err(rejection));
        }
    };
    match PendingUpload::verify(admin, UploadKind::GalleryThumbnail, &photo.thumbnail_path).await? {
        Ok(thumbnail) => Ok(Ok((original, thumbnail))),
        Err(rejection) => {
            original.discard().await?;

            Ok(Err(rejection))
        }
    }
}

#[derive(Serialize)]
struct PhotoFields {
    id: u64,
    url: Option<String>,
    alt: String,
    caption: Option<String>,
    album_id: Option<u64>,
    meetup_id: Option<u64>,
    taken_on: Option<String>,
    sort_order: i32,
    published: bool,
}

pub async fn edit(photo: GalleryPhoto) -> laravel::Result<Page> {
    let fields = PhotoFields {
        url: photo.thumbnail_url().await.ok(),
        id: photo.id,
        alt: photo.alt,
        caption: photo.caption,
        album_id: photo.album_id,
        meetup_id: photo.meetup_id,
        taken_on: photo.taken_on.map(|taken_on| taken_on.to_string()),
        sort_order: photo.sort_order,
        published: photo.published,
    };

    Ok(inertia::render(
        "admin/photos/Edit",
        props! { photo => fields, albums => album_options().await?, meetups => meetup_options().await? },
    ))
}

pub async fn update(mut photo: GalleryPhoto, Valid(form): Valid<PhotoForm>) -> laravel::Result<Redirect> {
    update!(photo {
        alt: &form.alt,
        caption: form.caption.clone(),
        album_id: form.album_id,
        meetup_id: form.meetup_id,
        taken_on: form.taken_on,
        sort_order: form.sort_order,
        published: form.published,
    })
    .await?;

    inertia::flash("toast", "Saved")?;
    Ok(redirect!(edit, &photo))
}

#[laravel::query]
pub struct AfterDelete {
    /// `list` sends the admin to the photos list, for a photo deleted from its own edit page.
    then: Option<String>,
}

pub async fn destroy(photo: GalleryPhoto, Query(after): Query<AfterDelete>) -> laravel::Result<Redirect> {
    photo.delete_with_files().await?;

    inertia::flash("toast", "Deleted")?;
    Ok(match after.then.as_deref() {
        Some("list") => redirect!(index),
        _ => Redirect::back(),
    })
}

/// Where a photo uploaded to `album` (or to no album) goes: after the last one there.
pub async fn next_sort_order(album: Option<u64>) -> laravel::Result<i32> {
    let last = GalleryPhoto::query()
        .filter(in_album(album))
        .order_by(GalleryPhoto::sort_order.desc())
        .first()
        .await?;
    Ok(last.map_or(1, |photo| photo.sort_order + 1))
}

/// The photos of one album, or the ones in no album.
pub fn in_album(album: Option<u64>) -> db::Condition {
    match album {
        Some(id) => GalleryPhoto::album_id.eq(Some(id)),
        None => GalleryPhoto::album_id.is_null(),
    }
}

pub fn date(date: civil::Date) -> String {
    date.strftime("%b %-d, %Y").to_string()
}

/// The upload form: each photo's uploaded files with its alt text and caption, and what they share.
#[laravel::input]
#[validate(authorize(AdminPolicy::access_panel))]
pub struct PhotoUpload {
    #[validate(bail, required, max_items(20))]
    photos: Vec<UploadedPhoto>,
    #[validate(exists(GalleryAlbum::id), label = "album")]
    album_id: Option<u64>,
    #[validate(exists(Meetup::id), label = "meetup")]
    meetup_id: Option<u64>,
    #[validate(label = "date taken")]
    taken_on: Option<civil::Date>,
    #[serde(default)]
    published: bool,
}

/// A photo the browser uploaded: the keys it was given and the size it scaled the photo to.
#[laravel::input]
pub struct UploadedPhoto {
    #[validate(required, max_length(255))]
    path: String,
    #[validate(required, max_length(255), label = "thumbnail path")]
    thumbnail_path: String,
    #[validate(between(1, 4800))]
    width: u32,
    #[validate(between(1, 4800))]
    height: u32,
    #[validate(required, max_length(255), label = "alt text")]
    alt: String,
    #[validate(max_length(500))]
    caption: Option<String>,
}

#[laravel::input]
#[validate(authorize(AdminPolicy::access_panel))]
pub struct PhotoForm {
    #[validate(required, max_length(255), label = "alt text")]
    alt: String,
    #[validate(max_length(500))]
    caption: Option<String>,
    #[validate(exists(GalleryAlbum::id), label = "album")]
    album_id: Option<u64>,
    #[validate(exists(Meetup::id), label = "meetup")]
    meetup_id: Option<u64>,
    #[validate(label = "date taken")]
    taken_on: Option<civil::Date>,
    #[serde(default)]
    #[validate(label = "sort order")]
    sort_order: i32,
    #[serde(default)]
    published: bool,
}

/// The table's "Delete selected" bulk action.
pub mod selected {
    use super::*;
    use crate::http::handlers::admin::table::Selection;

    pub async fn destroy(Valid(selection): Valid<Selection>) -> laravel::Result<Redirect> {
        for photo in GalleryPhoto::query()
            .filter(GalleryPhoto::id.is_in(selection.ids))
            .get()
            .await?
        {
            photo.delete_with_files().await?;
        }

        inertia::flash("toast", "Deleted")?;
        Ok(Redirect::back())
    }
}
