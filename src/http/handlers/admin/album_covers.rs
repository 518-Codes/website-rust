//! Choosing the photo that stands for an album, or clearing the choice so the first photo does.

use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{AdminPolicy, GalleryAlbum, GalleryPhoto};

#[laravel::input]
#[validate(authorize(AdminPolicy::access_panel))]
pub struct Cover {
    photo_id: Option<u64>,
}

pub async fn update(mut album: GalleryAlbum, Valid(input): Valid<Cover>) -> laravel::Result<Redirect> {
    if let Some(photo_id) = input.photo_id {
        let in_album = album.photos().filter(GalleryPhoto::id.eq(photo_id)).exists().await?;
        if !in_album {
            invalid!(photo_id => "That photo isn't in this album.");
        }
    }

    update!(album {
        cover_photo_id: input.photo_id
    })
    .await?;

    inertia::flash("toast", "Cover saved")?;
    Ok(Redirect::back())
}
