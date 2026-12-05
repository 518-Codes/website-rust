//! Images pasted, dropped, or picked in the editor. The browser shrinks each one, drops its metadata
//! (such as a photo's GPS position), and sends it straight to the bucket (see `post_image_uploads`).
//! This is the last step: the browser says the file is there, and the app checks what arrived.

use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::models::{PendingUpload, Post, UploadKind, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UploadedImage {
    #[validate(required, max_length(255))]
    path: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<UploadedImage>,
) -> laravel::Result<Json<Value>> {
    if let Err(rejection) = PendingUpload::verify(user.id, UploadKind::PostImage, &form.path).await? {
        invalid!(path => rejection.message());
    }

    Ok(Json(
        json!({ "path": form.path, "url": Post::image_url(&form.path).await? }),
    ))
}
