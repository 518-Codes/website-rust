//! Commenting on a post, and editing or deleting your own comment. Replies are one level deep: a
//! reply to a reply joins the top-level comment's thread.

use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{
    LocalDateTime, Post, PostComment, PostCommentPolicy, PostPolicy, Report, ReportableType, Resolution, User,
};

#[laravel::input]
#[validate(authenticated)]
pub struct CommentInput {
    #[validate(required, max_length(10_000))]
    body: String,
    parent_id: Option<u64>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    post: Post,
    Valid(input): Valid<CommentInput>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(
        user.can(PostPolicy::view, &post).await? && post.is_published() && !post.is_hidden(),
        404,
    )?;

    let parent_id = match input.parent_id {
        Some(id) => {
            let parent = PostComment::query()
                .filter(PostComment::id.eq(id) & PostComment::post_id.eq(post.id))
                .first_or_fail()
                .await?;
            Some(parent.parent_id.unwrap_or(parent.id))
        }
        None => None,
    };

    let comment = create!(PostComment {
        post_id: post.id,
        user_id: user.id,
        parent_id,
        body: input.body.trim(),
    })
    .await?;

    Ok(Redirect::to(format!("/posts/{}#comment-{}", post.slug, comment.id)))
}

#[laravel::input]
#[validate(authorize(PostCommentPolicy::update, route("post_comment")))]
pub struct CommentEdit {
    #[validate(required, max_length(10_000))]
    body: String,
}

pub async fn update(mut comment: PostComment, Valid(input): Valid<CommentEdit>) -> laravel::Result<Redirect> {
    update!(comment {
        body: input.body.trim(),
        edited_at: Some(LocalDateTime::now())
    })
    .await?;

    redirect_to(&comment).await
}

/// Removes the comment, or, when it has replies, clears it and leaves a placeholder so the thread
/// still reads.
pub async fn destroy(Authenticated(user): Authenticated<User>, comment: PostComment) -> laravel::Result<Redirect> {
    user.authorize(PostCommentPolicy::delete, &comment).await?;

    delete(comment.clone(), None).await?;

    let post = Post::find_or_fail(comment.post_id).await?;
    Ok(Redirect::to(format!("/posts/{}#comments", post.slug)))
}

/// Deletes a comment as its author or a moderator does it, closing its reports.
pub async fn delete(mut comment: PostComment, moderator: Option<&User>) -> laravel::Result<()> {
    Report::resolve(ReportableType::Comment, comment.id, Resolution::Deleted, moderator).await?;

    let has_replies = PostComment::query()
        .filter(PostComment::parent_id.eq(Some(comment.id)))
        .exists()
        .await?;
    if has_replies {
        update!(comment {
            body: "",
            deleted_at: Some(LocalDateTime::now())
        })
        .await?;
    } else {
        comment.delete().await?;
    }

    Ok(())
}

async fn redirect_to(comment: &PostComment) -> laravel::Result<Redirect> {
    let post = Post::find_or_fail(comment.post_id).await?;

    Ok(Redirect::to(format!("/posts/{}#comment-{}", post.slug, comment.id)))
}
