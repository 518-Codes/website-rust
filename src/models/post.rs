use laravel::auth::policy;
use laravel::db::Condition;
use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use super::{LocalDateTime, User};
use crate::markdown;

/// An article a member wrote, stored as Markdown. Its slug follows the title while it's a draft and
/// never changes once it has been published, so links stay put.
#[model(table = "rust_posts")]
pub struct Post {
    pub id: u64,
    pub user_id: u64,
    pub title: String,
    pub subtitle: Option<String>,
    pub slug: String,
    pub body: String,
    #[default]
    pub excerpt: String,
    pub cover_image_path: Option<String>,
    #[default]
    pub reading_minutes: u32,
    #[default]
    pub status: PostStatus,
    pub published_at: Option<LocalDateTime>,
    pub hidden_at: Option<LocalDateTime>,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to_many(
        table = "rust_post_post_tag",
        foreign_join_key = "post_id",
        related_join_key = "post_tag_id"
    )]
    pub tags: BelongsToMany<PostTag>,
    #[has_many]
    pub comments: HasMany<PostComment>,
    #[has_many]
    pub reactions: HasMany<PostReaction>,
}

impl Post {
    /// Where pasted, dropped, and cover images go on the `public` disk (the bucket on Cloud).
    pub const IMAGE_DISK: &'static str = "public";
    pub const IMAGE_DIRECTORY: &'static str = "posts";

    /// Slugs that would shadow a route under `/posts`.
    const RESERVED_SLUGS: [&'static str; 4] = ["new", "feed.xml", "drafts", "images"];

    /// Posts anyone may read: published and not hidden by a moderator.
    pub fn is_visible() -> Condition {
        Post::status.eq(PostStatus::Published) & Post::hidden_at.is_null()
    }

    pub fn is_published(&self) -> bool {
        self.status == PostStatus::Published
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden_at.is_some()
    }

    /// A slug for `title` that no other post has: `title-slug`, then `title-slug-2`, and so on.
    pub async fn unique_slug(title: &str, except: Option<u64>) -> laravel::Result<String> {
        let mut base: String = title.slug().chars().take(80).collect();
        base = base.trim_end_matches('-').to_owned();
        if base.is_empty() || Self::RESERVED_SLUGS.contains(&base.as_str()) {
            base = format!("post-{}", if base.is_empty() { "untitled" } else { &base });
        }

        let mut slug = base.clone();
        for suffix in 2.. {
            let taken = Post::query()
                .filter(Post::slug.eq(&slug))
                .when(except.is_some(), |query| {
                    query.filter(Post::id.ne(except.unwrap_or_default()))
                })
                .exists()
                .await?;
            if !taken {
                break;
            }
            slug = format!("{base}-{suffix}");
        }
        Ok(slug)
    }

    /// The URL of the cover image, or of an image under the post's directory.
    pub async fn image_url(path: &str) -> laravel::Result<String> {
        laravel::storage::disk(Self::IMAGE_DISK)?.url(path).await
    }

    /// The URL that images in posts must start with: the public disk's `posts/` directory.
    pub async fn image_base_url() -> laravel::Result<String> {
        let url = Self::image_url(Self::IMAGE_DIRECTORY).await?;
        Ok(format!("{}/", url.trim_end_matches('/')))
    }

    pub async fn render(&self) -> laravel::Result<markdown::Article> {
        Ok(markdown::article(&self.body, &Self::image_base_url().await?))
    }
}

/// `rust_posts.status`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PostStatus {
    #[default]
    Draft,
    Published,
}

/// A free-form topic, such as `rust`. Separate from the meetup `tags`.
#[model(table = "rust_post_tags")]
pub struct PostTag {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to_many(
        table = "rust_post_post_tag",
        foreign_join_key = "post_tag_id",
        related_join_key = "post_id"
    )]
    pub posts: BelongsToMany<Post>,
}

impl PostTag {
    pub const LIMIT: usize = 5;

    /// The tags named in `names`, created when they don't exist yet. Names are lowercased, trimmed
    /// of `#`, deduplicated, and capped at [`Self::LIMIT`].
    pub async fn find_or_create_all(names: &[String]) -> laravel::Result<Vec<PostTag>> {
        let mut tags: Vec<PostTag> = Vec::new();
        for name in names {
            let name = name.trim().trim_start_matches('#').trim().to_lowercase();
            let slug = name.slug();
            if slug.is_empty() || tags.iter().any(|tag| tag.slug == slug) {
                continue;
            }
            let tag = match PostTag::query().filter(PostTag::slug.eq(&slug)).first().await? {
                Some(tag) => tag,
                None => {
                    create!(PostTag {
                        name: name.chars().take(30).collect::<String>(),
                        slug
                    })
                    .await?
                }
            };
            tags.push(tag);
            if tags.len() == Self::LIMIT {
                break;
            }
        }
        Ok(tags)
    }
}

/// A comment on a post, or a reply to one. Replies are one level deep: `parent_id` is always a
/// top-level comment.
#[model(table = "rust_post_comments")]
pub struct PostComment {
    pub id: u64,
    pub post_id: u64,
    pub user_id: u64,
    pub parent_id: Option<u64>,
    pub body: String,
    pub edited_at: Option<LocalDateTime>,
    pub hidden_at: Option<LocalDateTime>,
    /// Set when the author deletes a comment that has replies: the body is cleared and a
    /// placeholder keeps the thread readable.
    pub deleted_at: Option<LocalDateTime>,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to]
    pub post: BelongsTo<Post>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

/// One member's reaction of one kind on a post.
#[model(table = "rust_post_reactions")]
pub struct PostReaction {
    pub id: u64,
    pub post_id: u64,
    pub user_id: u64,
    pub kind: ReactionKind,
    pub created_at: LocalDateTime,
}

/// `rust_post_reactions.kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ReactionKind {
    ThumbsUp,
    Heart,
    Fire,
    MindBlown,
}

impl ReactionKind {
    pub const ALL: [Self; 4] = [Self::ThumbsUp, Self::Heart, Self::Fire, Self::MindBlown];

    pub fn value(self) -> &'static str {
        match self {
            Self::ThumbsUp => "thumbs_up",
            Self::Heart => "heart",
            Self::Fire => "fire",
            Self::MindBlown => "mind_blown",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::ThumbsUp => "👍",
            Self::Heart => "❤️",
            Self::Fire => "🔥",
            Self::MindBlown => "🤯",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ThumbsUp => "Thumbs up",
            Self::Heart => "Love",
            Self::Fire => "Fire",
            Self::MindBlown => "Mind blown",
        }
    }
}

/// A member who turned off emails about comments (see [`User::wants_comment_emails`]).
#[model(table = "rust_comment_email_opt_outs")]
pub struct CommentEmailOptOut {
    pub id: u64,
    pub user_id: u64,
    pub created_at: LocalDateTime,
}

/// A reader's report of a post or comment, for the moderators.
#[model(table = "rust_reports")]
pub struct Report {
    pub id: u64,
    pub reporter_id: u64,
    pub reportable_type: ReportableType,
    pub reportable_id: u64,
    pub reason: ReportReason,
    pub details: Option<String>,
    pub resolved_at: Option<LocalDateTime>,
    pub resolved_by: Option<u64>,
    pub resolution: Option<Resolution>,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[belongs_to(foreign_key = "reporter_id")]
    pub reporter: BelongsTo<User>,
}

impl Report {
    /// Closes every open report on the post or comment, recording what the moderator did.
    pub async fn resolve(
        reportable_type: ReportableType,
        reportable_id: u64,
        resolution: Resolution,
        moderator: Option<&User>,
    ) -> laravel::Result<()> {
        let open = Report::query().filter(
            Report::reportable_type.eq(reportable_type)
                & Report::reportable_id.eq(reportable_id)
                & Report::resolved_at.is_null(),
        );
        update!(open {
            resolved_at: Some(LocalDateTime::now()),
            resolved_by: moderator.map(|user| user.id),
            resolution: Some(resolution),
        })
        .await?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ReportableType {
    Post,
    Comment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ReportReason {
    Spam,
    Harassment,
    OffTopic,
    Other,
}

impl ReportReason {
    pub const ALL: [Self; 4] = [Self::Spam, Self::Harassment, Self::OffTopic, Self::Other];

    pub fn label(self) -> &'static str {
        match self {
            Self::Spam => "Spam",
            Self::Harassment => "Harassment or abuse",
            Self::OffTopic => "Off topic",
            Self::Other => "Something else",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    Dismissed,
    Hidden,
    Deleted,
}

/// Who may read and change posts. Admins may read hidden posts and drafts' existence is never
/// revealed to anyone else.
pub struct PostPolicy;

#[policy]
impl PostPolicy {
    pub fn view(user: Option<&User>, post: &Post) -> bool {
        (post.is_published() && !post.is_hidden())
            || user.is_some_and(|user| user.id == post.user_id || (user.is_admin && post.is_published()))
    }

    pub fn update(user: &User, post: &Post) -> bool {
        user.id == post.user_id
    }

    pub fn delete(user: &User, post: &Post) -> bool {
        user.id == post.user_id
    }
}

/// Only a comment's author may edit or delete it.
pub struct PostCommentPolicy;

#[policy]
impl PostCommentPolicy {
    pub fn update(user: &User, comment: &PostComment) -> bool {
        user.id == comment.user_id && comment.deleted_at.is_none()
    }

    pub fn delete(user: &User, comment: &PostComment) -> bool {
        user.id == comment.user_id && comment.deleted_at.is_none()
    }
}

#[factory(Post)]
pub struct PostFactory;

impl PostFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Post> {
        let title = fake.sentence();
        let slug = format!("{}-{}", title.slug(), fake.unique().number(1..1_000_000));
        let body = fake.paragraphs(3);

        create!(Post {
            user: User::factory(),
            title,
            slug,
            excerpt: markdown::excerpt(&body, 200),
            reading_minutes: markdown::reading_minutes(&body),
            body,
            status: PostStatus::Published,
            published_at: LocalDateTime::now(),
        })
    }

    pub fn draft(self) -> Self {
        self.state(|post, _| post.status(PostStatus::Draft).published_at(None::<LocalDateTime>))
    }

    pub fn hidden(self) -> Self {
        self.state(|post, _| post.hidden_at(LocalDateTime::now()))
    }
}

#[factory(PostComment)]
pub struct PostCommentFactory;

impl PostCommentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PostComment> {
        create!(PostComment {
            post: Post::factory(),
            user: User::factory(),
            body: fake.paragraph(),
        })
    }
}
