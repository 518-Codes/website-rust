//! Comments on posts: who may write them, how they render, editing and deleting your own, and the
//! emails they send.

use app::models::{Post, PostComment, User};
use app::notifications::PostCommented;
use laravel::model::create;
use laravel::notification;
use laravel::testing::prelude::*;

async fn post() -> laravel::Result<Post> {
    let author = create!(User::factory() { name: "Ada Lovelace", username: "ada" }).await?;
    create!(Post::factory() { user_id: author.id, title: "Hello forum", slug: "hello-forum" }).await
}

fn comments_url(post: &Post) -> String {
    format!("/posts/{}/comments", post.slug)
}

#[laravel::test]
async fn a_verified_member_comments_and_replies_one_level_deep(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let grace = create!(User::factory() { name: "Grace Hopper" }).await?;

    app.post(comments_url(&post))
        .acting_as(&grace)
        .form([("body", "Nice **write-up**!\n\n```rust\nlet x = 1;\n```")])
        .await
        .assert_redirect_contains("/posts/hello-forum#comment-");
    app.get("/posts/hello-forum")
        .await
        .assert_see("Grace Hopper")
        .assert_see_html("<strong>write-up</strong>")
        .assert_see_html(r#"<span class="hl-"#);
    let top = PostComment::query().first_or_fail().await?;

    app.post(comments_url(&post))
        .acting_as(&grace)
        .form([("body", "A reply"), ("parent_id", &top.id.to_string())])
        .await
        .assert_redirect();
    let reply = PostComment::first_where(PostComment::body.eq("A reply"))
        .await?
        .unwrap();
    assert_eq!(reply.parent_id, Some(top.id));

    // A reply to a reply joins the top-level comment's thread.
    app.post(comments_url(&post))
        .acting_as(&grace)
        .form([("body", "A reply to the reply"), ("parent_id", &reply.id.to_string())])
        .await
        .assert_redirect();
    let nested = PostComment::first_where(PostComment::body.eq("A reply to the reply"))
        .await?
        .unwrap();
    assert_eq!(nested.parent_id, Some(top.id));

    Ok(())
}

#[laravel::test]
async fn guests_and_unverified_members_cannot_comment(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let unverified = User::factory().unverified().create().await?;

    app.post(comments_url(&post))
        .form([("body", "Hi")])
        .await
        .assert_redirect_to("/login");
    app.post(comments_url(&post))
        .acting_as(&unverified)
        .form([("body", "Hi")])
        .await
        .assert_redirect_to("/verify-email");
    app.assert_database_count("rust_post_comments", 0).await;

    // The article says why instead of showing the form.
    app.get(format!("/posts/{}", post.slug))
        .acting_as(&unverified)
        .await
        .assert_see("Verify your email to comment");

    Ok(())
}

#[laravel::test]
async fn nobody_comments_on_a_draft_or_hidden_post(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let draft = create!(Post::factory().draft() { user_id: author.id }).await?;
    let hidden = create!(Post::factory().hidden() { user_id: author.id }).await?;

    for post in [&draft, &hidden] {
        app.post(comments_url(post))
            .acting_as(&author)
            .form([("body", "Hi")])
            .await
            .assert_not_found();
    }
    app.assert_database_count("rust_post_comments", 0).await;

    Ok(())
}

#[laravel::test]
async fn raw_html_and_images_in_a_comment_never_reach_readers(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let body = "<script>alert('c')</script> <img src=x onerror=alert(1)> \
                [x](javascript:alert(2))\n\n![pixel](https://tracker.example/p.png)\n\n# Huge heading";
    create!(PostComment::factory() { post_id: post.id, body }).await?;

    app.get(format!("/posts/{}", post.slug))
        .await
        .assert_ok()
        .assert_dont_see_html("<script>alert")
        .assert_dont_see_html("<img src=x")
        .assert_dont_see_html(r#"href="javascript"#)
        .assert_dont_see_html(r#"<img src="https://tracker.example"#)
        .assert_see_html("<h4>Huge heading</h4>")
        .assert_see_html("&lt;script&gt;");

    Ok(())
}

#[laravel::test]
async fn only_its_author_edits_or_deletes_a_comment(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let grace = User::factory().create().await?;
    let other = User::factory().create().await?;
    let comment = create!(PostComment::factory() { post_id: post.id, user_id: grace.id, body: "First" }).await?;
    let url = format!("/comments/{}", comment.id);

    app.put(&url)
        .acting_as(&other)
        .form([("body", "Defaced")])
        .await
        .assert_forbidden();
    app.delete(&url).acting_as(&other).await.assert_forbidden();

    app.put(&url)
        .acting_as(&grace)
        .form([("body", "Edited")])
        .await
        .assert_redirect();
    app.get("/posts/hello-forum")
        .await
        .assert_see("Edited")
        .assert_see("edited");
    let edited = PostComment::find_or_fail(comment.id).await?;
    assert_eq!(edited.body, "Edited");
    assert!(edited.edited_at.is_some());

    app.delete(&url).acting_as(&grace).await.assert_redirect();
    app.assert_model_missing(&comment).await;

    Ok(())
}

#[laravel::test]
async fn deleting_a_comment_with_replies_leaves_a_placeholder(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let grace = User::factory().create().await?;
    let top = create!(PostComment::factory() { post_id: post.id, user_id: grace.id, body: "Secret take" }).await?;
    create!(PostComment::factory() { post_id: post.id, parent_id: top.id, body: "I disagree" }).await?;

    app.delete(format!("/comments/{}", top.id))
        .acting_as(&grace)
        .await
        .assert_redirect_to("/posts/hello-forum#comments");
    app.get("/posts/hello-forum")
        .await
        .assert_dont_see("Secret take")
        .assert_see("I disagree")
        .assert_see("This comment was deleted");
    let top = PostComment::find_or_fail(top.id).await?;
    assert!(top.deleted_at.is_some() && top.body.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_comment_emails_the_post_author(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let author = User::find_or_fail(post.user_id).await?;
    let grace = create!(User::factory() { name: "Grace Hopper" }).await?;
    let notifications = notification::fake();

    app.post(comments_url(&post))
        .acting_as(&grace)
        .form([("body", "Loved the **code** samples")])
        .await
        .assert_redirect();

    notifications.assert_sent_to_where::<PostCommented>(&author, |sent| {
        let email = &sent.notification().email;
        sent.queued()
            && email.commenter == "Grace Hopper"
            && email.excerpt == "Loved the code samples"
            && !email.is_reply
            && email.url.contains("/posts/hello-forum#comment-")
            && sent.mail().is_some_and(|mail| mail.subject().contains("Hello forum"))
    });
    notifications.assert_not_sent_to::<PostCommented>(&grace);

    Ok(())
}

#[laravel::test]
async fn a_reply_emails_the_parent_comments_author_too_but_never_the_replier(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let author = User::find_or_fail(post.user_id).await?;
    let grace = User::factory().create().await?;
    let parent = create!(PostComment::factory() { post_id: post.id, user_id: grace.id }).await?;
    let notifications = notification::fake();

    // The post's author replies to Grace: only Grace hears about it.
    app.post(comments_url(&post))
        .acting_as(&author)
        .form([("body", "Thanks!"), ("parent_id", &parent.id.to_string())])
        .await
        .assert_redirect();

    notifications.assert_sent_to_where::<PostCommented>(&grace, |sent| sent.notification().email.is_reply);
    notifications.assert_not_sent_to::<PostCommented>(&author);
    notifications.assert_sent_times::<PostCommented>(1);

    Ok(())
}

#[laravel::test]
async fn members_who_turn_off_comment_emails_get_none(app: Application) -> laravel::Result<()> {
    let quiet = create!(User::factory() { username: "quiet" }).await?;
    let post = create!(Post::factory() { user_id: quiet.id }).await?;

    // The profile editor's checkbox, left unticked. The preference lives outside
    // `notification_preferences`, which keeps the PHP cast's four keys.
    app.post("/members/quiet")
        .acting_as(&quiet)
        .form([("pref_announcements", "on")])
        .await
        .assert_redirect_to("/members/quiet");
    assert!(!User::find_or_fail(quiet.id).await?.wants_comment_emails().await?);
    let stored = User::find_or_fail(quiet.id)
        .await?
        .stored_notification_preferences
        .unwrap();
    assert!(serde_json::to_value(stored)?.get("post_comments").is_none());
    app.get("/members/quiet/edit")
        .acting_as(&quiet)
        .await
        .assert_dont_see_html(r#"name="pref_post_comments" checked"#);

    let notifications = notification::fake();
    app.post(comments_url(&post))
        .acting_as(&User::factory().create().await?)
        .form([("body", "Hi")])
        .await
        .assert_redirect();
    notifications.assert_nothing_sent();

    // Ticking it again turns the emails back on.
    app.post("/members/quiet")
        .acting_as(&quiet)
        .form([("pref_post_comments", "on")])
        .await
        .assert_redirect_to("/members/quiet");
    assert!(User::find_or_fail(quiet.id).await?.wants_comment_emails().await?);

    Ok(())
}

#[laravel::test]
async fn commenting_is_rate_limited(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let grace = User::factory().create().await?;

    for attempt in 1..=5 {
        app.post(comments_url(&post))
            .acting_as(&grace)
            .form([("body", format!("Comment {attempt}"))])
            .await
            .assert_redirect();
    }
    app.post(comments_url(&post))
        .acting_as(&grace)
        .form([("body", "One too many")])
        .await
        .assert_too_many_requests();
    app.assert_database_count("rust_post_comments", 5).await;

    Ok(())
}
