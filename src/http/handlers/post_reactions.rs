//! Reacting to a post. Each member has at most one reaction of each kind on a post. The buttons
//! send JSON and get the new counts back; without JavaScript they post a form and come back.

use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::http::handlers::posts;
use crate::models::{LocalDateTime, Post, PostPolicy, PostReaction, ReactionKind, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Reaction {
    kind: ReactionKind,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    post: Post,
    input: ValidRequest<Reaction>,
) -> laravel::Result<Response> {
    let (reaction, request) = input.into_parts();
    visible(&user, &post).await?;

    let exists = mine(&user, &post, reaction.kind).exists().await?;
    if !exists {
        create!(PostReaction {
            post_id: post.id,
            user_id: user.id,
            kind: reaction.kind,
            created_at: LocalDateTime::now(),
        })
        .await?;
    }

    respond(&request, &user, &post).await
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    post: Post,
    input: ValidRequest<Reaction>,
) -> laravel::Result<Response> {
    let (reaction, request) = input.into_parts();
    visible(&user, &post).await?;

    mine(&user, &post, reaction.kind).delete().await?;

    respond(&request, &user, &post).await
}

fn mine(user: &User, post: &Post, kind: ReactionKind) -> laravel::db::Builder<PostReaction> {
    PostReaction::query()
        .filter(PostReaction::post_id.eq(post.id) & PostReaction::user_id.eq(user.id) & PostReaction::kind.eq(kind))
}

async fn visible(user: &User, post: &Post) -> laravel::Result<()> {
    laravel::abort_unless(
        user.can(PostPolicy::view, post).await? && post.is_published() && !post.is_hidden(),
        404,
    )
}

async fn respond(request: &Request, user: &User, post: &Post) -> laravel::Result<Response> {
    if request.expects_json() {
        let reactions = posts::reactions(post, Some(user)).await?;
        return Ok(Json(json!({ "reactions": reactions })).into_response());
    }

    Ok(Redirect::to(format!("/posts/{}#reactions", post.slug)).into_response())
}
