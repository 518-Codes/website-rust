//! Images pasted, dropped, or picked in the editor. Each is decoded and encoded again before it's
//! stored, which drops its metadata (such as a photo's GPS position) and caps its width.

use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::models::{Post, User};
use crate::services::images;

const MAX_WIDTH: u32 = 2400;

#[laravel::input]
#[validate(authenticated)]
pub struct NewImage {
    #[validate(required, image, max_kilobytes(8192))]
    image: UploadedFile,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewImage>,
) -> laravel::Result<Json<Value>> {
    let bytes = form.image.bytes().await?;
    let Some(image) = images::reencode(&bytes, MAX_WIDTH) else {
        invalid!(image => "That image couldn't be read.");
    };

    let path = format!(
        "{}/{}/{}.{}",
        Post::IMAGE_DIRECTORY,
        user.id,
        laravel::str::random(32).to_lowercase(),
        image.extension
    );
    laravel::storage::disk(Post::IMAGE_DISK)?
        .put(&path, image.bytes)
        .await?;

    Ok(Json(json!({ "path": path, "url": Post::image_url(&path).await? })))
}
