//! The gallery's albums: the list, and the create and edit pages. An album's edit page also lists
//! its photos, which can be uploaded, reordered, and picked as the cover from there.

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde::Serialize;

use super::table::{self, TableQuery};
use crate::models::{AdminPolicy, GalleryAlbum, GalleryPhoto, Meetup};

#[derive(Serialize)]
struct AlbumRow {
    id: u64,
    title: String,
    slug: String,
    meetup: Option<String>,
    photos_count: u64,
    sort_order: i32,
    published: bool,
}

pub async fn index(Query(query): Query<TableQuery>) -> laravel::Result<Page> {
    let mut albums = GalleryAlbum::query()
        .with(GalleryAlbum::meetup)
        .with_count(GalleryAlbum::photos);
    if let Some(search) = query.search() {
        albums = albums.filter(GalleryAlbum::title.contains(search));
    }
    albums = match query.sort(&["title", "sort_order"]) {
        Some(("title", desc)) => albums.order_by(if desc {
            GalleryAlbum::title.desc()
        } else {
            GalleryAlbum::title.asc()
        }),
        Some((_, desc)) => albums.order_by(if desc {
            GalleryAlbum::sort_order.desc()
        } else {
            GalleryAlbum::sort_order.asc()
        }),
        None => albums.order_by(GalleryAlbum::sort_order),
    };
    let albums = albums
        .order_by(GalleryAlbum::id.desc())
        .paginate(query.per_page())
        .await?
        .with_query_string()
        .map(|album| AlbumRow {
            id: album.id,
            photos_count: album.photos.count(),
            title: album.title,
            slug: album.slug,
            meetup: album.meetup.as_ref().map(|meetup| meetup.title.clone()),
            sort_order: album.sort_order,
            published: album.published,
        });

    Ok(inertia::render("admin/albums/Index", props! { albums, table => query }))
}

pub async fn create() -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/albums/Create",
        props! { meetups => meetup_options().await? },
    ))
}

pub async fn store(Valid(form): Valid<AlbumForm>) -> laravel::Result<Redirect> {
    let album = create!(GalleryAlbum {
        title: &form.title,
        slug: &form.slug,
        description: form.description.clone(),
        meetup_id: form.meetup_id,
        sort_order: form.sort_order,
        published: form.published,
    })
    .await?;

    inertia::flash("toast", "Created")?;
    Ok(redirect!(edit, &album))
}

#[derive(Serialize)]
struct AlbumFields {
    id: u64,
    title: String,
    slug: String,
    description: Option<String>,
    meetup_id: Option<u64>,
    sort_order: i32,
    published: bool,
}

#[derive(Serialize)]
struct PhotoCard {
    id: u64,
    thumbnail_url: Option<String>,
    alt: String,
    published: bool,
    is_cover: bool,
}

pub async fn edit(album: GalleryAlbum) -> laravel::Result<Page> {
    let photos = album
        .photos()
        .order_by(GalleryPhoto::sort_order)
        .order_by(GalleryPhoto::id)
        .get()
        .await?;
    let mut cards = Vec::with_capacity(photos.len());
    for photo in photos {
        cards.push(PhotoCard {
            thumbnail_url: photo.thumbnail_url().await.ok(),
            is_cover: Some(photo.id) == album.cover_photo_id,
            id: photo.id,
            alt: photo.alt,
            published: photo.published,
        });
    }
    let fields = AlbumFields {
        id: album.id,
        title: album.title,
        slug: album.slug,
        description: album.description,
        meetup_id: album.meetup_id,
        sort_order: album.sort_order,
        published: album.published,
    };

    Ok(inertia::render(
        "admin/albums/Edit",
        props! { album => fields, photos => cards, meetups => meetup_options().await? },
    ))
}

pub async fn update(mut album: GalleryAlbum, Valid(form): Valid<AlbumForm>) -> laravel::Result<Redirect> {
    update!(album {
        title: &form.title,
        slug: &form.slug,
        description: form.description.clone(),
        meetup_id: form.meetup_id,
        sort_order: form.sort_order,
        published: form.published,
    })
    .await?;

    inertia::flash("toast", "Saved")?;
    Ok(redirect!(edit, &album))
}

/// Deletes the album and keeps its photos, which become photos with no album. Photos hidden by an
/// unpublished album are unpublished first, so deleting the album doesn't put them on the site.
pub async fn destroy(album: GalleryAlbum) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        let photos = GalleryPhoto::query().filter(GalleryPhoto::album_id.eq(Some(album.id)));
        if !album.published {
            update!(photos { published: false }).await?;
        }
        update!(photos { album_id: None::<u64> }).await?;
        album.delete().await
    })
    .await?;

    inertia::flash("toast", "Deleted")?;
    Ok(redirect!(index))
}

#[derive(Serialize)]
pub struct AlbumOption {
    id: u64,
    title: String,
}

pub async fn album_options() -> laravel::Result<Vec<AlbumOption>> {
    Ok(GalleryAlbum::query()
        .order_by(GalleryAlbum::title)
        .get()
        .await?
        .into_iter()
        .map(|album| AlbumOption {
            id: album.id,
            title: album.title,
        })
        .collect())
}

#[derive(Serialize)]
pub struct MeetupOption {
    id: u64,
    title: String,
    date: String,
}

pub async fn meetup_options() -> laravel::Result<Vec<MeetupOption>> {
    Ok(Meetup::query()
        .order_by(Meetup::starts_at.desc())
        .get()
        .await?
        .into_iter()
        .map(|meetup| MeetupOption {
            id: meetup.id,
            title: meetup.title,
            date: table::date_time(meetup.starts_at),
        })
        .collect())
}

/// The create and edit form.
#[laravel::input]
pub struct AlbumForm {
    #[validate(required, max_length(150))]
    title: String,
    #[validate(required, max_length(255))]
    slug: String,
    description: Option<String>,
    #[validate(exists(Meetup::id), label = "meetup")]
    meetup_id: Option<u64>,
    #[serde(default)]
    #[validate(label = "sort order")]
    sort_order: i32,
    #[serde(default)]
    published: bool,
}

impl ValidatesRequest for AlbumForm {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.can(AdminPolicy::access_panel, ()).await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let mut unique = Rule::unique(GalleryAlbum::slug);
        if request.route("gallery_album").is_some() {
            let album: GalleryAlbum = request.model("gallery_album").await?;
            unique = unique.ignore(album.id);
        }

        Ok(rules.field("slug", [unique]))
    }
}
