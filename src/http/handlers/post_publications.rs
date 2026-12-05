//! Publishing a post, and taking it back to a draft. Its slug freezes at the first publish.

use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::models::{LocalDateTime, Post, PostPolicy, PostStatus, User};

pub async fn store(Authenticated(user): Authenticated<User>, mut post: Post) -> laravel::Result<Json<Value>> {
    user.authorize(PostPolicy::update, &post).await?;
    if post.title.trim().is_empty() {
        invalid!(title => "Give your post a title before you publish it.");
    }
    if post.body.trim().is_empty() {
        invalid!(body => "Write something before you publish.");
    }

    let published_at = post.published_at.unwrap_or_else(LocalDateTime::now);
    update!(post {
        status: PostStatus::Published,
        published_at: Some(published_at)
    })
    .await?;

    Ok(Json(
        json!({ "status": post.status, "url": format!("/posts/{}", post.slug) }),
    ))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, mut post: Post) -> laravel::Result<Json<Value>> {
    user.authorize(PostPolicy::update, &post).await?;

    update!(post {
        status: PostStatus::Draft
    })
    .await?;

    Ok(Json(json!({ "status": post.status })))
}
