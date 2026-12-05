//! Every member's posts, for the moderators: hide or unhide one, or delete it.

use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use super::table::{self, TableQuery};
use crate::http::handlers::posts as public_posts;
use crate::models::{AdminPolicy, LocalDateTime, Post, PostStatus, Report, ReportableType, Resolution, User};

#[derive(Serialize)]
struct PostRow {
    id: u64,
    title: String,
    url: String,
    author: String,
    status: PostStatus,
    hidden: bool,
    comments: u64,
    open_reports: u64,
    published_at: Option<String>,
    updated_at: String,
}

pub async fn index(Query(query): Query<TableQuery>) -> laravel::Result<Page> {
    let mut posts = Post::query()
        .with(Post::user)
        .with_count(Post::comments)
        .join("users", User::id.eq(Post::user_id));
    if let Some(search) = query.search() {
        posts = posts.filter(Post::title.contains(search) | User::name.contains(search));
    }
    posts = match query.sort(&["title", "published_at"]) {
        Some(("title", desc)) => posts.order_by(if desc { Post::title.desc() } else { Post::title.asc() }),
        Some((_, desc)) => posts.order_by(if desc {
            Post::published_at.desc()
        } else {
            Post::published_at.asc()
        }),
        None => posts.order_by(Post::updated_at.desc()),
    };
    let posts = posts
        .order_by(Post::id.desc())
        .paginate(query.per_page())
        .await?
        .with_query_string();

    let ids: Vec<u64> = posts.items().iter().map(|post| post.id).collect();
    let reports = open_reports(ReportableType::Post, ids).await?;
    let posts = posts.map(|post| PostRow {
        id: post.id,
        title: post.title.clone(),
        url: format!("/posts/{}", post.slug),
        author: post.user.name.clone(),
        status: post.status,
        hidden: post.is_hidden(),
        comments: post.comments.count(),
        open_reports: reports.get(&post.id).copied().unwrap_or_default(),
        published_at: post.published_at.map(table::date_time),
        updated_at: table::since(post.updated_at),
    });

    Ok(inertia::render("admin/posts/Index", props! { posts, table => query }))
}

#[laravel::input]
#[validate(authorize(AdminPolicy::access_panel))]
pub struct Visibility {
    pub hidden: bool,
}

pub async fn update(
    Authenticated(moderator): Authenticated<User>,
    post: Post,
    Valid(input): Valid<Visibility>,
) -> laravel::Result<Redirect> {
    set_hidden(post, input.hidden, &moderator).await?;

    inertia::flash("toast", if input.hidden { "Hidden" } else { "Visible again" })?;
    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(moderator): Authenticated<User>, post: Post) -> laravel::Result<Redirect> {
    public_posts::delete(&post, Some(&moderator)).await?;

    inertia::flash("toast", "Deleted")?;
    Ok(Redirect::back())
}

/// Hides the post from everyone but its author, closing its open reports, or shows it again.
pub async fn set_hidden(mut post: Post, hidden: bool, moderator: &User) -> laravel::Result<()> {
    update!(post {
        hidden_at: hidden.then(LocalDateTime::now)
    })
    .await?;
    if hidden {
        Report::resolve(ReportableType::Post, post.id, Resolution::Hidden, Some(moderator)).await?;
    }
    Ok(())
}

/// How many open reports each of the posts or comments has.
pub async fn open_reports(kind: ReportableType, ids: Vec<u64>) -> laravel::Result<HashMap<u64, u64>> {
    let reports = Report::query()
        .filter(Report::reportable_type.eq(kind) & Report::reportable_id.is_in(ids) & Report::resolved_at.is_null())
        .get()
        .await?;
    Ok(reports.into_iter().fold(HashMap::new(), |mut counts, report| {
        *counts.entry(report.reportable_id).or_default() += 1;
        counts
    }))
}
