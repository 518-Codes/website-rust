//! The live previews in the post editor and the comment box: exactly the HTML readers get.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::markdown;
use crate::models::Post;

#[laravel::input]
#[validate(authenticated)]
pub struct Preview {
    #[serde(default)]
    #[validate(max_length(100_000))]
    body: String,
    /// Render as a comment: no images and small headings.
    #[serde(default)]
    comment: bool,
}

pub async fn store(Valid(preview): Valid<Preview>) -> laravel::Result<Json<Value>> {
    if preview.comment {
        return Ok(Json(
            json!({ "html": markdown::comment(&preview.body), "contents": [] }),
        ));
    }

    let article = markdown::article(&preview.body, &Post::image_base_url().await?);

    Ok(Json(json!({ "html": article.html, "contents": article.contents })))
}
