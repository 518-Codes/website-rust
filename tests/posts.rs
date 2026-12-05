//! Posts: reading them, writing them in the editor, and who may do which.

use app::models::{Post, PostReaction, PostStatus, PostTag, ReactionKind, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

async fn ada() -> laravel::Result<User> {
    create!(User::factory() { name: "Ada Lovelace", username: "ada" }).await
}

async fn post_by(author: &User, title: &str, body: &str) -> laravel::Result<Post> {
    create!(Post::factory() { user_id: author.id, title, slug: title.slug(), body }).await
}

const ARTICLE: &str = "\
Intro paragraph about the build.

## Setup

```rust
fn main() {
    println!(\"hello\");
}
```

## Deploying

Ship it.

### Rollbacks

Undo it.
";

#[laravel::test]
async fn guests_read_the_index_and_an_article_with_highlighted_code(app: Application) -> laravel::Result<()> {
    let ada = ada().await?;
    let post = post_by(&ada, "Shipping Rust on Cloud", ARTICLE).await?;

    app.get("/posts")
        .await
        .assert_ok()
        .assert_see("Shipping Rust on Cloud")
        .assert_see("Ada Lovelace");

    app.get(format!("/posts/{}", post.slug))
        .await
        .assert_ok()
        .assert_see_html("<h1")
        .assert_see("Shipping Rust on Cloud")
        // syntect's classes, so the code is colored without any script.
        .assert_see_html(r#"<span class="hl-"#)
        .assert_see_html(r#"class="language-rust""#)
        // Three headings make a table of contents linking to them.
        .assert_see_html(r##"href="#h-setup""##)
        .assert_see_html(r##"href="#h-rollbacks""##)
        .assert_see_html(r#"id="h-deploying""#)
        .assert_see_html(r#"<meta property="og:type" content="article">"#)
        .assert_see_html(r#"<meta property="og:title""#)
        .assert_see_html(r#"type="application/rss+xml""#);

    Ok(())
}

#[laravel::test]
async fn a_short_post_has_no_table_of_contents(app: Application) -> laravel::Result<()> {
    let post = post_by(&ada().await?, "Short", "## Only heading\n\nText.").await?;

    app.get(format!("/posts/{}", post.slug))
        .await
        .assert_ok()
        .assert_see_html(r#"id="h-only-heading""#)
        .assert_dont_see_html(r#"<nav class="contents""#)
        .assert_dont_see_html(r#"<details class="contents-mobile""#);

    Ok(())
}

#[laravel::test]
async fn raw_html_in_a_post_never_reaches_readers(app: Application) -> laravel::Result<()> {
    let body = "\
<script>alert('x')</script>

<img src=x onerror=\"alert('img')\">

<iframe src=\"https://evil.example\"></iframe>

[click me](javascript:alert('link')) and [data](data:text/html;base64,PHNjcmlwdD4=)

![remote](https://evil.example/track.png)

```\"><script>alert('fence')</script>
code
```
";
    let post = post_by(&ada().await?, "Sneaky", body).await?;

    let response = app.get(format!("/posts/{}", post.slug)).await;
    response
        .assert_ok()
        .assert_dont_see_html("<script>alert")
        .assert_dont_see_html("<img src=x")
        .assert_dont_see_html("<iframe")
        .assert_dont_see_html("javascript:alert")
        .assert_dont_see_html("data:text/html")
        .assert_dont_see_html(r#"<img src="https://evil.example"#)
        // The author's text shows as text.
        .assert_see_html("&lt;script&gt;alert(");
    let html = response.text();
    let start = html.find(r#"id="post-body""#).expect("the article body");
    let end = start + html[start..].find("</div>").expect("the end of the body");
    let body_html = &html[start..end];
    assert!(
        !body_html.contains("<script"),
        "no script tag in the article: {body_html}"
    );
    assert!(!body_html.contains("<img"), "no image from another site: {body_html}");

    Ok(())
}

#[laravel::test]
async fn drafts_and_hidden_posts_are_only_for_their_author(app: Application) -> laravel::Result<()> {
    let ada = ada().await?;
    let reader = User::factory().create().await?;
    let draft = create!(Post::factory().draft() { user_id: ada.id, title: "Half done" }).await?;
    let hidden = create!(Post::factory().hidden() { user_id: ada.id, title: "Taken down" }).await?;

    for post in [&draft, &hidden] {
        app.get(format!("/posts/{}", post.slug)).await.assert_not_found();
        app.get(format!("/posts/{}", post.slug))
            .acting_as(&reader)
            .await
            .assert_not_found();
        app.get(format!("/posts/{}", post.slug))
            .acting_as(&ada)
            .await
            .assert_ok();
    }
    app.get("/posts")
        .await
        .assert_dont_see("Half done")
        .assert_dont_see("Taken down");
    app.get("/posts/feed.xml")
        .await
        .assert_dont_see("Half done")
        .assert_dont_see("Taken down");
    app.get("/members/ada")
        .await
        .assert_dont_see("Half done")
        .assert_dont_see("Taken down");
    app.get("/members/ada")
        .acting_as(&ada)
        .await
        .assert_see("Half done")
        .assert_see("Taken down");

    Ok(())
}

#[laravel::test]
async fn the_index_filters_by_tag(app: Application) -> laravel::Result<()> {
    let ada = ada().await?;
    let rust = post_by(&ada, "Rust post", "Body.").await?;
    post_by(&ada, "PHP post", "Body.").await?;
    let tag = create!(PostTag {
        name: "rust",
        slug: "rust"
    })
    .await?;
    rust.tags().attach(&tag).await?;

    app.get("/posts?tag=rust")
        .await
        .assert_ok()
        .assert_see("Rust post")
        .assert_dont_see("PHP post");
    app.get("/posts?tag=nope").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_feed_lists_published_posts_as_rss(app: Application) -> laravel::Result<()> {
    let post = post_by(&ada().await?, "Feed & friends", "Some <b>bold</b> **text**.").await?;

    let response = app.get("/posts/feed.xml").await;
    response
        .assert_ok()
        .assert_header("content-type", "application/rss+xml; charset=utf-8");
    let xml = response.text();
    assert!(xml.starts_with("<?xml"), "{xml}");
    assert!(xml.contains("<title>Feed &amp; friends</title>"), "{xml}");
    assert!(xml.contains(&format!("/posts/{}</link>", post.slug)), "{xml}");
    // The description is escaped HTML, and the author's raw HTML is escaped inside it.
    assert!(xml.contains("&lt;strong&gt;text&lt;/strong&gt;"), "{xml}");
    assert!(!xml.contains("<b>"), "{xml}");

    Ok(())
}

#[laravel::test]
async fn a_profile_lists_the_members_posts(app: Application) -> laravel::Result<()> {
    let ada = ada().await?;
    post_by(&ada, "My first post", "Body.").await?;
    post_by(&User::factory().create().await?, "Someone else's post", "Body.").await?;

    app.get("/members/ada")
        .await
        .assert_ok()
        .assert_see("My first post")
        .assert_dont_see("Someone else's post");

    Ok(())
}

#[laravel::test]
async fn guests_and_unverified_members_cannot_open_the_editor(app: Application) -> laravel::Result<()> {
    let unverified = User::factory().unverified().create().await?;

    app.get("/posts/new").await.assert_redirect_to("/login");
    app.get("/posts/new")
        .acting_as(&unverified)
        .await
        .assert_redirect_to("/verify-email");
    app.post("/posts")
        .acting_as(&unverified)
        .json(json!({ "title": "Spam", "body": "Spam" }))
        .await
        .assert_forbidden();
    app.assert_database_count("rust_posts", 0).await;

    app.get("/posts/new")
        .acting_as(&ada().await?)
        .await
        .assert_ok()
        .assert_inertia()
        .component("posts/Editor");

    Ok(())
}

#[laravel::test]
async fn a_member_drafts_saves_and_publishes_a_post(app: Application) -> laravel::Result<()> {
    let ada = ada().await?;

    let response = app
        .post("/posts")
        .acting_as(&ada)
        .json(json!({ "title": "Hello forum", "body": "First draft.", "tags": ["Rust", "#rust", "Web Dev"] }))
        .await;
    response.assert_ok();
    let id = response.json()["id"].as_u64().expect("the new post's id");
    let post = Post::find_or_fail(id).await?;
    assert_eq!((post.slug.as_str(), post.status), ("hello-forum", PostStatus::Draft));
    let tags: Vec<String> = post.tags().get().await?.into_iter().map(|tag| tag.slug).collect();
    assert_eq!(tags.len(), 2, "rust once, and web-dev: {tags:?}");

    // Autosave: the slug follows the title while it's a draft.
    let words = "word ".repeat(700);
    app.put(format!("/posts/{id}"))
        .acting_as(&ada)
        .json(json!({ "title": "Hello, forum!", "body": words }))
        .await
        .assert_ok()
        .assert_json_path("slug", "hello-forum");
    app.put(format!("/posts/{id}"))
        .acting_as(&ada)
        .json(json!({ "title": "Hello again", "body": words }))
        .await
        .assert_ok()
        .assert_json_path("slug", "hello-again");
    assert_eq!(
        Post::find_or_fail(id).await?.reading_minutes,
        4,
        "700 words at 230 a minute"
    );

    app.post(format!("/posts/{id}/publication"))
        .acting_as(&ada)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("url", "/posts/hello-again");
    app.get("/posts").await.assert_see("Hello again");

    // Once published, the slug stays put so links keep working.
    app.put(format!("/posts/{id}"))
        .acting_as(&ada)
        .json(json!({ "title": "Renamed", "body": words }))
        .await
        .assert_ok()
        .assert_json_path("slug", "hello-again");

    Ok(())
}

#[laravel::test]
async fn publishing_needs_a_title_and_a_body(app: Application) -> laravel::Result<()> {
    let ada = ada().await?;
    let post = create!(Post::factory().draft() { user_id: ada.id, title: "", body: "" }).await?;

    app.post(format!("/posts/{}/publication", post.id))
        .acting_as(&ada)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["title"]);
    assert_eq!(Post::find_or_fail(post.id).await?.status, PostStatus::Draft);

    Ok(())
}

#[laravel::test]
async fn only_the_author_changes_or_deletes_a_post(app: Application) -> laravel::Result<()> {
    let ada = ada().await?;
    let other = User::factory().create().await?;
    let post = post_by(&ada, "Mine", "Body.").await?;

    app.get(format!("/posts/{}/edit", post.id))
        .acting_as(&other)
        .await
        .assert_forbidden();
    app.put(format!("/posts/{}", post.id))
        .acting_as(&other)
        .json(json!({ "title": "Defaced", "body": "x" }))
        .await
        .assert_forbidden();
    app.delete(format!("/posts/{}/publication", post.id))
        .acting_as(&other)
        .json(json!({}))
        .await
        .assert_forbidden();
    app.delete(format!("/posts/{}", post.id))
        .acting_as(&other)
        .json(json!({}))
        .await
        .assert_forbidden();
    assert_eq!(Post::find_or_fail(post.id).await?.title, "Mine");

    app.delete(format!("/posts/{}", post.id))
        .acting_as(&ada)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("redirect", "/members/ada");
    app.assert_model_missing(&post).await;

    Ok(())
}

#[laravel::test]
async fn a_cover_image_must_be_the_members_own_upload(app: Application) -> laravel::Result<()> {
    let ada = ada().await?;

    let response = app
        .post("/posts")
        .acting_as(&ada)
        .json(json!({ "title": "Covers", "cover_image_path": "avatars/someone-else.png" }))
        .await;
    let id = response.json()["id"].as_u64().unwrap();
    assert_eq!(Post::find_or_fail(id).await?.cover_image_path, None);

    let own = format!("posts/{}/cover.jpg", ada.id);
    app.put(format!("/posts/{id}"))
        .acting_as(&ada)
        .json(json!({ "title": "Covers", "cover_image_path": own }))
        .await
        .assert_ok();
    assert_eq!(Post::find_or_fail(id).await?.cover_image_path, Some(own));

    Ok(())
}

#[laravel::test]
async fn pasted_images_are_stored_under_posts(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let ada = ada().await?;

    let response = app
        .post("/posts/images")
        .acting_as(&ada)
        .header("Accept", "application/json")
        .attach("image", Attachment::fake_image("screenshot.png", 3000, 100))
        .await;
    response.assert_ok();
    let path = response.json()["path"].as_str().unwrap().to_owned();
    assert!(
        path.starts_with(&format!("posts/{}/", ada.id)) && path.ends_with(".png"),
        "{path}"
    );
    disk.assert_exists(&path).await;
    let stored = image::load_from_memory(&storage::disk("public")?.get(&path).await?).unwrap();
    assert_eq!(stored.width(), 2400, "wide images are scaled down");

    app.post("/posts/images")
        .acting_as(&ada)
        .header("Accept", "application/json")
        .attach("image", Attachment::fake("notes.pdf", 10))
        .await
        .assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn only_images_uploaded_to_posts_render_inline(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let base = Post::image_base_url().await?;
    let body = format!("![ours]({base}1/a.png)\n\n![theirs](https://tracker.example/pixel.png)");
    let post = post_by(&ada().await?, "Pictures", &body).await?;
    assert!(base.ends_with("/posts/"), "{base}");

    app.get(format!("/posts/{}", post.slug))
        .await
        .assert_see_html(&format!(r#"<img src="{base}1/a.png""#))
        .assert_dont_see_html(r#"<img src="https://tracker.example"#)
        .assert_see_html(r#"href="https://tracker.example/pixel.png""#);

    Ok(())
}

#[laravel::test]
async fn members_react_to_a_post_once_per_kind(app: Application) -> laravel::Result<()> {
    let post = post_by(&ada().await?, "Reactable", "Body.").await?;
    let reader = User::factory().create().await?;
    let url = format!("/posts/{}/reactions", post.slug);

    for _ in 0..2 {
        app.post(&url)
            .acting_as(&reader)
            .json(json!({ "kind": "fire" }))
            .await
            .assert_ok();
    }
    let fires = PostReaction::query()
        .filter(PostReaction::post_id.eq(post.id) & PostReaction::kind.eq(ReactionKind::Fire))
        .count()
        .await?;
    assert_eq!(fires, 1);

    app.delete(&url)
        .acting_as(&reader)
        .json(json!({ "kind": "fire" }))
        .await
        .assert_ok();
    app.assert_database_count("rust_post_reactions", 0).await;

    app.post(&url)
        .json(json!({ "kind": "fire" }))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn starting_posts_is_rate_limited(app: Application) -> laravel::Result<()> {
    let ada = ada().await?;

    for attempt in 1..=5 {
        app.post("/posts")
            .acting_as(&ada)
            .json(json!({ "title": format!("Post {attempt}") }))
            .await
            .assert_ok();
    }
    app.post("/posts")
        .acting_as(&ada)
        .json(json!({ "title": "One too many" }))
        .await
        .assert_too_many_requests();

    Ok(())
}
