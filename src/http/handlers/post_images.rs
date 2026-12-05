//! Images pasted, dropped, or picked in the editor. Each is decoded and encoded again before it's
//! stored, which drops its metadata (such as a photo's GPS position) and caps its width.

use std::io::Cursor;

use image::{ImageFormat, ImageReader};
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::models::{Post, User};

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
    let Some((encoded, extension)) = reencode(&bytes) else {
        invalid!(image => "That image couldn't be read.");
    };

    let path = format!(
        "{}/{}/{}.{extension}",
        Post::IMAGE_DIRECTORY,
        user.id,
        laravel::str::random(32).to_lowercase()
    );
    laravel::storage::disk(Post::IMAGE_DISK)?.put(&path, encoded).await?;

    Ok(Json(json!({ "path": path, "url": Post::image_url(&path).await? })))
}

/// The image without its metadata, no wider than [`MAX_WIDTH`]: JPEG stays JPEG, and PNG, GIF
/// (its first frame), and WebP become PNG, which keeps transparency.
fn reencode(bytes: &[u8]) -> Option<(Vec<u8>, &'static str)> {
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let format = reader.format()?;
    let mut image = reader.decode().ok()?;
    if image.width() > MAX_WIDTH {
        image = image.resize(MAX_WIDTH, u32::MAX, image::imageops::FilterType::Lanczos3);
    }

    let mut encoded = Cursor::new(Vec::new());
    let extension = match format {
        ImageFormat::Jpeg => {
            image.to_rgb8().write_to(&mut encoded, ImageFormat::Jpeg).ok()?;
            "jpg"
        }
        _ => {
            image.write_to(&mut encoded, ImageFormat::Png).ok()?;
            "png"
        }
    };

    Some((encoded.into_inner(), extension))
}
