//! Signed URLs for the browser to upload gallery photos with. The browser shrinks each photo, strips
//! its metadata, and sends it and its thumbnail straight to the bucket; saving the photos then
//! checks what arrived (see `photos::store`).

use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use crate::models::{AdminPolicy, PendingUpload, UploadKind, UploadTarget, User};

#[laravel::input]
#[validate(authorize(AdminPolicy::access_panel))]
pub struct NewUploads {
    /// How many photos the browser is about to upload, each with a thumbnail.
    #[validate(required, between(1, 20))]
    count: u8,
}

#[derive(Serialize)]
struct PhotoTargets {
    photo: UploadTarget,
    thumbnail: UploadTarget,
}

pub async fn store(
    Authenticated(admin): Authenticated<User>,
    Valid(input): Valid<NewUploads>,
) -> laravel::Result<Json<Value>> {
    let mut uploads = Vec::with_capacity(usize::from(input.count));
    for _ in 0..input.count {
        uploads.push(PhotoTargets {
            photo: PendingUpload::issue(admin.id, UploadKind::GalleryPhoto, "image/jpeg").await?,
            thumbnail: PendingUpload::issue(admin.id, UploadKind::GalleryThumbnail, "image/jpeg").await?,
        });
    }

    Ok(Json(json!({ "uploads": uploads })))
}
