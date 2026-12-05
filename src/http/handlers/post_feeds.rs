//! The RSS feed of the latest posts, optionally for one tag (`?tag=rust`).

use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::models::{Post, PostTag};

const LIMIT: u64 = 20;

#[laravel::query]
pub struct FeedFilters {
    tag: Option<String>,
}

#[derive(Serialize)]
struct FeedItem {
    title: String,
    url: String,
    author: String,
    published: String,
    tags: Vec<String>,
    html: String,
}

pub async fn show(Query(filters): Query<FeedFilters>) -> laravel::Result<Response> {
    let tag = filters.tag.filter(|tag| !tag.is_empty());
    let posts = Post::query()
        .filter(Post::is_visible())
        .when(tag.is_some(), |query| {
            query.has_where(Post::tags, PostTag::slug.eq(tag.clone().unwrap_or_default()))
        })
        .with((Post::user, Post::tags))
        .order_by(Post::published_at.desc())
        .order_by(Post::id.desc())
        .limit(LIMIT)
        .get()
        .await?;

    let mut items = Vec::with_capacity(posts.len());
    for post in &posts {
        items.push(FeedItem {
            title: post.title.clone(),
            url: laravel::url::to(&format!("/posts/{}", post.slug)),
            author: post.user.name.clone(),
            published: post
                .published_at
                .map(|at| at.zoned().strftime("%a, %d %b %Y %H:%M:%S %z").to_string())
                .unwrap_or_default(),
            tags: post.tags.iter().map(|tag| tag.name.clone()).collect(),
            html: post.render().await?.html,
        });
    }

    let feed: View = view(
        "posts.feed",
        data! {
            items,
            tag,
            link => laravel::url::to("/posts"),
            self_url => laravel::url::to("/posts/feed.xml"),
        },
    );
    Ok(feed
        .with_header("content-type", "application/rss+xml; charset=utf-8")
        .into_response())
}
