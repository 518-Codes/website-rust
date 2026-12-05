//! Publishing a photo, and taking it off the site.

use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::GalleryPhoto;

pub async fn store(photo: GalleryPhoto) -> laravel::Result<Redirect> {
    set_published(photo, true).await?;

    inertia::flash("toast", "Published")?;
    Ok(Redirect::back())
}

pub async fn destroy(photo: GalleryPhoto) -> laravel::Result<Redirect> {
    set_published(photo, false).await?;

    inertia::flash("toast", "Unpublished")?;
    Ok(Redirect::back())
}

async fn set_published(mut photo: GalleryPhoto, published: bool) -> laravel::Result<()> {
    update!(photo { published }).await?;
    Ok(())
}
