//! Posts: the index, an article with its comments, and the editor. Readers get server-rendered
//! views like the rest of the site; the editor is an Inertia page behind a verified login, saving
//! with JSON requests.

use std::collections::HashMap;

use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::view::{Html, View};
use serde::Serialize;
use serde_json::{Value, json};

use crate::markdown::{self, Heading};
use crate::models::{
    PendingUpload, Post, PostComment, PostCommentPolicy, PostPolicy, PostReaction, PostStatus, PostTag, ReactionKind,
    Report, ReportReason, ReportableType, Resolution, UploadKind, User,
};

const PER_PAGE: u64 = 15;

/// A table of contents appears once a post has this many `##` and `###` headings.
const CONTENTS_MINIMUM: usize = 3;

#[laravel::query]
pub struct PostFilters {
    tag: Option<String>,
}

pub async fn index(Query(filters): Query<PostFilters>) -> laravel::Result<View> {
    let tag = match filters.tag.as_deref().filter(|tag| !tag.is_empty()) {
        Some(slug) => Some(PostTag::query().filter(PostTag::slug.eq(slug)).first_or_fail().await?),
        None => None,
    };

    let posts = Post::query()
        .filter(Post::is_visible())
        .when(tag.is_some(), |query| {
            let slug = tag.as_ref().map(|tag| tag.slug.clone()).unwrap_or_default();
            query.has_where(Post::tags, PostTag::slug.eq(slug))
        })
        .with((Post::user, Post::tags))
        .with_count(Post::comments)
        .order_by(Post::published_at.desc())
        .order_by(Post::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();

    let mut cards = Vec::with_capacity(posts.items().len());
    for post in posts.items() {
        cards.push(PostCard::new(post, post.comments.count()).await?);
    }

    Ok(view(
        "posts.index",
        data! {
            title => match &tag {
                Some(tag) => format!("#{} · posts · 518.codes", tag.name),
                None => "posts · 518.codes".to_owned(),
            },
            description => "Things members of 518.codes built and learned, written up for the rest of us.",
            posts => cards,
            tag,
            tags => popular_tags().await?,
            newer_url => posts.previous_page_url(),
            older_url => posts.next_page_url(),
            feed_url => laravel::url::to("/posts/feed.xml"),
        },
    ))
}

pub async fn show(auth: Auth<User>, session: Session, post: Post) -> laravel::Result<View> {
    let viewer = auth.user().await?;
    if !auth.can(PostPolicy::view, &post).await? {
        return Err(laravel::abort(404));
    }
    let is_author = viewer.as_ref().is_some_and(|user| user.id == post.user_id);
    let is_admin = viewer.as_ref().is_some_and(|user| user.is_admin);

    let mut post = post;
    post.load((Post::user, Post::tags)).await?;
    let article = post.render().await?;
    let author = Author::new(&post.user).await?;

    let comments = comment_threads(&post, viewer.as_ref()).await?;
    let comment_count = comments.iter().map(|comment| 1 + comment.replies.len()).sum::<usize>();
    let card = PostCard::new(&post, comment_count as u64).await?;
    let reactions = reactions(&post, viewer.as_ref()).await?;

    let contents: Vec<Heading> = if article.contents.len() >= CONTENTS_MINIMUM {
        article.contents
    } else {
        Vec::new()
    };
    let tag_names: Vec<String> = post.tags.iter().map(|tag| tag.name.clone()).collect();

    Ok(view(
        "posts.show",
        data! {
            title => format!("{} · 518.codes", post.title),
            description => if post.excerpt.is_empty() { post.subtitle.clone().unwrap_or_default() } else { post.excerpt.clone() },
            og_type => "article",
            og_image => card.cover_url.clone(),
            article_published_time => post.published_at.map(|at| at.iso8601()),
            article_author => post.user.name.clone(),
            article_tags => tag_names,
            post => card,
            author,
            contents,
            comments,
            comment_count,
            reactions,
            is_author,
            is_admin,
            is_hidden => post.is_hidden(),
            is_draft => !post.is_published(),
            viewer => viewer.as_ref().map(|user| json!({ "verified": user.has_verified_email(), "username": user.username })),
            report_reasons => ReportReason::ALL.map(|reason| json!({ "value": reason, "label": reason.label() })),
            status => session.get::<String>("status"),
            feed_url => laravel::url::to("/posts/feed.xml"),
        },
    )
    .with_html("body_html", Html::raw(article.html)))
}

pub async fn create() -> laravel::Result<Page> {
    Ok(inertia::render(
        "posts/Editor",
        props! { post => Value::Null, tag_suggestions => tag_suggestions().await? },
    ))
}

pub async fn edit(user: Authenticated<User>, mut post: Post) -> laravel::Result<Page> {
    user.authorize(PostPolicy::update, &post).await?;
    post.load(Post::tags).await?;

    Ok(inertia::render(
        "posts/Editor",
        props! { post => EditorPost::new(&post).await?, tag_suggestions => tag_suggestions().await? },
    ))
}

/// What the editor sends on every save. A draft may be saved half-written; publishing checks that
/// it has a title and a body.
#[laravel::input]
#[validate(authenticated)]
pub struct PostInput {
    #[serde(default)]
    #[validate(max_length(150))]
    title: String,
    #[validate(max_length(200))]
    subtitle: Option<String>,
    #[serde(default)]
    #[validate(max_length(100_000))]
    body: String,
    #[validate(max_length(255))]
    cover_image_path: Option<String>,
    #[serde(default)]
    #[validate(max_items(5), each(max_length(30)))]
    tags: Vec<String>,
}

/// Creates the draft on the editor's first save.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<PostInput>,
) -> laravel::Result<Json<Value>> {
    let slug = Post::unique_slug(&input.title, None).await?;
    let cover_image_path = issued_cover(&user, input.cover_image_path, None).await?;
    let mut post = create!(Post {
        user_id: user.id,
        title: input.title.trim(),
        subtitle: input.subtitle.filter(|subtitle| !subtitle.trim().is_empty()),
        slug,
        excerpt: markdown::excerpt(&input.body, 280),
        reading_minutes: markdown::reading_minutes(&input.body),
        body: input.body,
        cover_image_path,
    })
    .await?;
    sync_tags(&post, &input.tags).await?;
    post.load(Post::tags).await?;

    Ok(Json(json!(EditorPost::new(&post).await?)))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut post: Post,
    Valid(input): Valid<PostInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(PostPolicy::update, &post).await?;

    // The slug follows the title until the post is first published, then never changes...
    let slug = if post.published_at.is_none() && input.title.trim() != post.title {
        Post::unique_slug(&input.title, Some(post.id)).await?
    } else {
        post.slug.clone()
    };
    let cover_image_path = issued_cover(&user, input.cover_image_path, post.cover_image_path.as_deref()).await?;
    update!(post {
        title: input.title.trim(),
        subtitle: input.subtitle.filter(|subtitle| !subtitle.trim().is_empty()),
        slug,
        excerpt: markdown::excerpt(&input.body, 280),
        reading_minutes: markdown::reading_minutes(&input.body),
        body: input.body,
        cover_image_path,
    })
    .await?;
    sync_tags(&post, &input.tags).await?;
    post.load(Post::tags).await?;

    Ok(Json(json!(EditorPost::new(&post).await?)))
}

/// Deletes the post with its comments and reactions, and closes its reports.
pub async fn destroy(Authenticated(user): Authenticated<User>, post: Post) -> laravel::Result<Response> {
    user.authorize(PostPolicy::delete, &post).await?;

    delete(&post, None).await?;

    let profile = format!("/members/{}", user.username.unwrap_or_default());
    Ok(Json(json!({ "redirect": profile })).into_response())
}

/// Deletes a post and closes its reports, as the author or a moderator does it.
pub async fn delete(post: &Post, moderator: Option<&User>) -> laravel::Result<()> {
    let comment_ids: Vec<u64> = post.comments().get().await?.iter().map(|comment| comment.id).collect();
    for id in comment_ids {
        Report::resolve(ReportableType::Comment, id, Resolution::Deleted, moderator).await?;
    }
    Report::resolve(ReportableType::Post, post.id, Resolution::Deleted, moderator).await?;
    post.clone().delete().await?;

    Ok(())
}

/// A cover image only counts when it's the post's current cover, or an image this member uploaded
/// through the editor, which the app issued the key for.
async fn issued_cover(user: &User, path: Option<String>, current: Option<&str>) -> laravel::Result<Option<String>> {
    let Some(path) = path else { return Ok(None) };
    if current == Some(path.as_str()) {
        return Ok(Some(path));
    }
    let prefix = format!("{}/{}/", Post::IMAGE_DIRECTORY, user.id);
    if !path.starts_with(&prefix) || path.contains("..") {
        return Ok(None);
    }
    let issued = PendingUpload::query()
        .filter(
            PendingUpload::user_id.eq(user.id)
                & PendingUpload::kind.eq(UploadKind::PostImage)
                & PendingUpload::path.eq(&path),
        )
        .exists()
        .await?;

    Ok(issued.then_some(path))
}

async fn sync_tags(post: &Post, names: &[String]) -> laravel::Result<()> {
    let tags = PostTag::find_or_create_all(names).await?;
    let ids: Vec<u64> = tags.iter().map(|tag| tag.id).collect();
    post.tags().sync(&ids).await?;

    Ok(())
}

/// The tags on the most visible posts, for the index's filter.
async fn popular_tags() -> laravel::Result<Vec<TagCount>> {
    let tags = PostTag::query()
        .has_where(PostTag::posts, Post::is_visible())
        .with_count(PostTag::posts.query(|posts| posts.filter(Post::is_visible())))
        .get()
        .await?;
    let mut counts: Vec<TagCount> = tags
        .iter()
        .map(|tag| TagCount {
            name: tag.name.clone(),
            slug: tag.slug.clone(),
            count: tag.posts.count(),
        })
        .collect();
    counts.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    counts.truncate(20);

    Ok(counts)
}

async fn tag_suggestions() -> laravel::Result<Vec<String>> {
    Ok(popular_tags().await?.into_iter().map(|tag| tag.name).collect())
}

#[derive(Serialize)]
struct TagCount {
    name: String,
    slug: String,
    count: u64,
}

/// A post as the index, the profile, and the article header show it.
#[derive(Serialize)]
pub struct PostCard {
    pub id: u64,
    pub title: String,
    pub subtitle: Option<String>,
    pub slug: String,
    pub url: String,
    pub excerpt: String,
    pub reading_minutes: u32,
    pub published: Option<String>,
    pub published_iso: Option<String>,
    pub is_draft: bool,
    pub is_hidden: bool,
    pub cover_url: Option<String>,
    pub tags: Vec<TagLink>,
    pub comment_count: u64,
    pub author: Option<Author>,
}

#[derive(Serialize)]
pub struct TagLink {
    name: String,
    slug: String,
}

impl PostCard {
    /// The card for `post`, with its author and tags when they're loaded.
    pub async fn new(post: &Post, comment_count: u64) -> laravel::Result<Self> {
        let cover_url = match &post.cover_image_path {
            Some(path) => Some(Post::image_url(path).await?),
            None => None,
        };
        let author = match post.user.try_loaded() {
            Some(user) => Some(Author::new(user).await?),
            None => None,
        };

        Ok(Self {
            id: post.id,
            title: if post.title.is_empty() {
                "Untitled".into()
            } else {
                post.title.clone()
            },
            subtitle: post.subtitle.clone(),
            slug: post.slug.clone(),
            url: laravel::url::to(&format!("/posts/{}", post.slug)),
            excerpt: post.excerpt.clone(),
            reading_minutes: post.reading_minutes,
            published: post.published_at.map(|at| at.format("%b %-d, %Y")),
            published_iso: post.published_at.map(|at| at.iso8601()),
            is_draft: !post.is_published(),
            is_hidden: post.is_hidden(),
            cover_url,
            tags: post
                .tags
                .try_loaded()
                .map(|tags| {
                    tags.iter()
                        .map(|tag| TagLink {
                            name: tag.name.clone(),
                            slug: tag.slug.clone(),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            comment_count,
            author,
        })
    }
}

/// A member as a byline or a comment shows them.
#[derive(Clone, Serialize)]
pub struct Author {
    pub name: String,
    pub username: Option<String>,
    pub headline: Option<String>,
    pub initials: String,
    pub avatar_url: Option<String>,
}

impl Author {
    pub async fn new(user: &User) -> laravel::Result<Self> {
        Ok(Self {
            name: user.name.clone(),
            username: user.username.clone(),
            headline: user.headline.clone(),
            initials: user.initials(),
            avatar_url: user.avatar_url().await?,
        })
    }
}

/// The post as the editor loads and saves it.
#[derive(Serialize)]
struct EditorPost {
    id: u64,
    title: String,
    subtitle: Option<String>,
    slug: String,
    body: String,
    cover_image_path: Option<String>,
    cover_url: Option<String>,
    tags: Vec<String>,
    status: PostStatus,
    is_hidden: bool,
    reading_minutes: u32,
    url: String,
    saved_at: String,
}

impl EditorPost {
    async fn new(post: &Post) -> laravel::Result<Self> {
        let cover_url = match &post.cover_image_path {
            Some(path) => Some(Post::image_url(path).await?),
            None => None,
        };

        Ok(Self {
            id: post.id,
            title: post.title.clone(),
            subtitle: post.subtitle.clone(),
            slug: post.slug.clone(),
            body: post.body.clone(),
            cover_image_path: post.cover_image_path.clone(),
            cover_url,
            tags: post
                .tags
                .try_loaded()
                .map(|tags| tags.iter().map(|tag| tag.name.clone()).collect())
                .unwrap_or_default(),
            status: post.status,
            is_hidden: post.is_hidden(),
            reading_minutes: post.reading_minutes,
            url: format!("/posts/{}", post.slug),
            saved_at: post.updated_at.iso8601(),
        })
    }
}

/// A comment as the article shows it, with its replies.
#[derive(Serialize)]
struct CommentView {
    id: u64,
    parent_id: Option<u64>,
    author: Author,
    posted: String,
    posted_iso: String,
    is_edited: bool,
    is_deleted: bool,
    is_hidden: bool,
    /// Sanitized HTML; empty when the comment is deleted, or hidden from this reader.
    html: String,
    /// The Markdown, for the author's edit form only.
    body: Option<String>,
    can_edit: bool,
    replies: Vec<CommentView>,
}

async fn comment_threads(post: &Post, viewer: Option<&User>) -> laravel::Result<Vec<CommentView>> {
    let comments = PostComment::query()
        .filter(PostComment::post_id.eq(post.id))
        .with(PostComment::user)
        .order_by(PostComment::created_at)
        .order_by(PostComment::id)
        .get()
        .await?;
    let is_admin = viewer.is_some_and(|user| user.is_admin);

    let mut views = Vec::with_capacity(comments.len());
    for comment in &comments {
        let can_edit = match viewer {
            Some(user) => user.can(PostCommentPolicy::update, comment).await?,
            None => false,
        };
        let readable = comment.deleted_at.is_none() && (comment.hidden_at.is_none() || is_admin);
        views.push(CommentView {
            id: comment.id,
            parent_id: comment.parent_id,
            author: Author::new(&comment.user).await?,
            posted: comment.created_at.diff_for_humans(),
            posted_iso: comment.created_at.iso8601(),
            is_edited: comment.edited_at.is_some(),
            is_deleted: comment.deleted_at.is_some(),
            is_hidden: comment.hidden_at.is_some(),
            html: if readable {
                markdown::comment(&comment.body)
            } else {
                String::new()
            },
            body: can_edit.then(|| comment.body.clone()),
            can_edit,
            replies: Vec::new(),
        });
    }

    let mut replies: HashMap<u64, Vec<CommentView>> = HashMap::new();
    let mut threads = Vec::new();
    for view in views {
        match view.parent_id {
            Some(parent) => replies.entry(parent).or_default().push(view),
            None => threads.push(view),
        }
    }
    for thread in &mut threads {
        thread.replies = replies.remove(&thread.id).unwrap_or_default();
    }

    Ok(threads)
}

#[derive(Serialize)]
pub struct ReactionCount {
    pub kind: ReactionKind,
    pub emoji: &'static str,
    pub label: &'static str,
    pub count: usize,
    pub reacted: bool,
}

pub async fn reactions(post: &Post, viewer: Option<&User>) -> laravel::Result<Vec<ReactionCount>> {
    let reactions = PostReaction::query()
        .filter(PostReaction::post_id.eq(post.id))
        .get()
        .await?;

    Ok(ReactionKind::ALL
        .iter()
        .map(|&kind| {
            let of_kind = reactions.iter().filter(|reaction| reaction.kind == kind);
            ReactionCount {
                kind,
                emoji: kind.emoji(),
                label: kind.label(),
                count: of_kind.clone().count(),
                reacted: viewer.is_some_and(|user| of_kind.clone().any(|reaction| reaction.user_id == user.id)),
            }
        })
        .collect())
}
