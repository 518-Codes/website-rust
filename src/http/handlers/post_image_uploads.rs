//! Signed URLs for the browser to upload post images with, to keys under the member's own folder.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{PendingUpload, UploadKind, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewUpload {
    #[validate(required, one_of("image/jpeg", "image/png"), label = "content type")]
    content_type: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewUpload>,
) -> laravel::Result<Json<Value>> {
    let target = PendingUpload::issue(user.id, UploadKind::PostImage, &input.content_type).await?;

    Ok(Json(json!(target)))
}
