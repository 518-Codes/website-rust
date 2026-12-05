//! Every comment on the forum, for the moderators: hide or unhide one, or delete it.

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use super::posts::{Visibility, open_reports};
use super::table::{self, TableQuery};
use crate::http::handlers::post_comments;
use crate::markdown;
use crate::models::{LocalDateTime, Post, PostComment, Report, ReportableType, Resolution, User};

#[derive(Serialize)]
struct CommentRow {
    id: u64,
    body: String,
    post: String,
    url: String,
    author: String,
    is_reply: bool,
    hidden: bool,
    deleted: bool,
    open_reports: u64,
    created_at: String,
}

pub async fn index(Query(query): Query<TableQuery>) -> laravel::Result<Page> {
    let mut comments = PostComment::query()
        .with((PostComment::user, PostComment::post))
        .join("users", User::id.eq(PostComment::user_id))
        .join("rust_posts", Post::id.eq(PostComment::post_id));
    if let Some(search) = query.search() {
        comments = comments
            .filter(PostComment::body.contains(search) | User::name.contains(search) | Post::title.contains(search));
    }
    comments = match query.sort(&["created_at"]) {
        Some((_, false)) => comments.order_by(PostComment::created_at.asc()),
        _ => comments.order_by(PostComment::created_at.desc()),
    };
    let comments = comments
        .order_by(PostComment::id.desc())
        .paginate(query.per_page())
        .await?
        .with_query_string();

    let ids: Vec<u64> = comments.items().iter().map(|comment| comment.id).collect();
    let reports = open_reports(ReportableType::Comment, ids).await?;
    let comments = comments.map(|comment| CommentRow {
        id: comment.id,
        body: summary(&comment),
        post: comment.post.title.clone(),
        url: format!("/posts/{}#comment-{}", comment.post.slug, comment.id),
        author: comment.user.name.clone(),
        is_reply: comment.parent_id.is_some(),
        hidden: comment.hidden_at.is_some(),
        deleted: comment.deleted_at.is_some(),
        open_reports: reports.get(&comment.id).copied().unwrap_or_default(),
        created_at: table::since(comment.created_at),
    });

    Ok(inertia::render(
        "admin/comments/Index",
        props! { comments, table => query },
    ))
}

pub async fn update(
    Authenticated(moderator): Authenticated<User>,
    comment: PostComment,
    Valid(input): Valid<Visibility>,
) -> laravel::Result<Redirect> {
    set_hidden(comment, input.hidden, &moderator).await?;

    inertia::flash("toast", if input.hidden { "Hidden" } else { "Visible again" })?;
    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(moderator): Authenticated<User>, comment: PostComment) -> laravel::Result<Redirect> {
    post_comments::delete(comment, Some(&moderator)).await?;

    inertia::flash("toast", "Deleted")?;
    Ok(Redirect::back())
}

/// Hides the comment behind a placeholder, closing its open reports, or shows it again.
pub async fn set_hidden(mut comment: PostComment, hidden: bool, moderator: &User) -> laravel::Result<()> {
    update!(comment {
        hidden_at: hidden.then(LocalDateTime::now)
    })
    .await?;
    if hidden {
        Report::resolve(ReportableType::Comment, comment.id, Resolution::Hidden, Some(moderator)).await?;
    }
    Ok(())
}

/// The start of the comment as plain text, for a table cell.
pub fn summary(comment: &PostComment) -> String {
    if comment.deleted_at.is_some() {
        return "(deleted by its author)".to_owned();
    }
    let text = markdown::excerpt(&comment.body, 140);
    if text.is_empty() {
        comment.body.chars().take(140).collect()
    } else {
        text
    }
}
