//! The public gallery: published albums as cards, then the published photos that belong to no
//! album, and each album's own page. Both are paginated, and their grids show thumbnails that load
//! lazily.

use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::models::{GalleryAlbum, GalleryPhoto, Meetup, MeetupStatus};

const ALBUMS_PER_PAGE: u64 = 12;
const LOOSE_PHOTOS_PER_PAGE: u64 = 24;
const ALBUM_PHOTOS_PER_PAGE: u64 = 48;

pub async fn index() -> laravel::Result<View> {
    let albums = GalleryAlbum::query()
        .filter(GalleryAlbum::is_visible() & GalleryAlbum::published_photos.exists())
        .with((
            GalleryAlbum::meetup,
            GalleryAlbum::published_photos
                .query(|photos| photos.order_by(GalleryPhoto::sort_order).order_by(GalleryPhoto::id)),
        ))
        .order_by(GalleryAlbum::sort_order)
        .order_by(GalleryAlbum::id.desc())
        .paginate(ALBUMS_PER_PAGE)
        .page_name("albums_page")
        .await?
        .with_query_string();
    let photos = GalleryPhoto::query()
        .filter(GalleryPhoto::is_visible() & GalleryPhoto::album_id.is_null())
        .with(GalleryPhoto::meetup)
        .order_by(GalleryPhoto::sort_order)
        .order_by(GalleryPhoto::id)
        .paginate(LOOSE_PHOTOS_PER_PAGE)
        .page_name("photos_page")
        .await?
        .with_query_string();

    let mut cards = Vec::with_capacity(albums.items().len());
    for album in albums.items() {
        cards.push(AlbumCard::new(album).await?);
    }
    let mut tiles = Vec::with_capacity(photos.items().len());
    for photo in photos.items() {
        tiles.push(PhotoTile::new(photo).await?);
    }

    Ok(view(
        "gallery.index",
        data! {
            title => "gallery · 518.codes",
            description => "Photos from 518.codes happy hours, build nights, and everything in between.",
            is_empty => cards.is_empty() && tiles.is_empty(),
            albums => cards,
            photos => tiles,
            newer_albums_url => albums.previous_page_url(),
            older_albums_url => albums.next_page_url(),
            newer_photos_url => photos.previous_page_url(),
            older_photos_url => photos.next_page_url(),
        },
    ))
}

pub async fn show(mut album: GalleryAlbum) -> laravel::Result<View> {
    if !album.published {
        return Err(laravel::abort(404));
    }
    album.load(GalleryAlbum::meetup).await?;

    let photos = album
        .photos()
        .filter(GalleryPhoto::published.eq(true))
        .with(GalleryPhoto::meetup)
        .order_by(GalleryPhoto::sort_order)
        .order_by(GalleryPhoto::id)
        .paginate(ALBUM_PHOTOS_PER_PAGE)
        .await?
        .with_query_string();
    let mut tiles = Vec::with_capacity(photos.items().len());
    for photo in photos.items() {
        tiles.push(PhotoTile::new(photo).await?);
    }

    Ok(view(
        "gallery.show",
        data! {
            title => format!("{} · gallery · 518.codes", album.title),
            description => album.description.clone().unwrap_or_default().limit(200),
            album => AlbumHeader::new(&album),
            photos => tiles,
            total => photos.total(),
            newer_url => photos.previous_page_url(),
            older_url => photos.next_page_url(),
        },
    ))
}

#[derive(Serialize)]
struct MeetupLink {
    title: String,
    url: String,
}

impl MeetupLink {
    /// A link to the meetup's page, unless it's a draft or cancelled.
    fn new(meetup: Option<&Meetup>) -> Option<Self> {
        let meetup = meetup.filter(|meetup| meetup.status == MeetupStatus::Published)?;
        Some(Self {
            title: meetup.title.clone(),
            url: format!("/events/{}", meetup.slug),
        })
    }
}

#[derive(Serialize)]
struct PhotoTile {
    url: String,
    thumbnail_url: String,
    alt: String,
    caption: Option<String>,
    width: u32,
    height: u32,
    taken: Option<String>,
    meetup: Option<MeetupLink>,
}

impl PhotoTile {
    async fn new(photo: &GalleryPhoto) -> laravel::Result<Self> {
        Ok(Self {
            url: photo.url().await?,
            thumbnail_url: photo.thumbnail_url().await?,
            alt: photo.alt.clone(),
            caption: photo.caption.clone().filter(|caption| !caption.is_empty()),
            width: photo.width,
            height: photo.height,
            taken: photo
                .taken_on
                .map(|taken_on| taken_on.strftime("%b %-d, %Y").to_string()),
            meetup: MeetupLink::new(photo.meetup.as_ref()),
        })
    }
}

#[derive(Serialize)]
struct AlbumCard {
    slug: String,
    title: String,
    cover_url: Option<String>,
    cover_alt: Option<String>,
    photo_count: usize,
    meta: String,
}

impl AlbumCard {
    async fn new(album: &GalleryAlbum) -> laravel::Result<Self> {
        let cover = album.cover(&album.published_photos);
        let cover_url = match cover {
            Some(photo) => Some(photo.thumbnail_url().await?),
            None => None,
        };

        Ok(Self {
            slug: album.slug.clone(),
            title: album.title.clone(),
            cover_alt: cover.map(|photo| photo.alt.clone()),
            cover_url,
            photo_count: album.published_photos.len(),
            meta: match public_meetup(album) {
                Some(meetup) => format!("{} · {}", meetup.title, when(album)),
                None => when(album),
            },
        })
    }
}

#[derive(Serialize)]
struct AlbumHeader {
    title: String,
    description: Option<String>,
    date: String,
    meetup: Option<MeetupLink>,
}

impl AlbumHeader {
    fn new(album: &GalleryAlbum) -> Self {
        Self {
            title: album.title.clone(),
            description: album.description.clone().filter(|description| !description.is_empty()),
            date: when(album),
            meetup: MeetupLink::new(album.meetup.as_ref()),
        }
    }
}

/// The date of the album's public meetup, or the month the album was added when it has none.
fn when(album: &GalleryAlbum) -> String {
    match public_meetup(album) {
        Some(meetup) => meetup.starts_at.format("%b %-d, %Y"),
        None => album.created_at.format("%B %Y"),
    }
}

fn public_meetup(album: &GalleryAlbum) -> Option<&Meetup> {
    album
        .meetup
        .as_ref()
        .filter(|meetup| meetup.status == MeetupStatus::Published)
}
