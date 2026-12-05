//! Readers reporting posts and comments, and the moderators acting on them in `/admin`.

use app::models::{Post, PostComment, Report, ReportableType, Resolution, User};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn post() -> laravel::Result<Post> {
    let author = create!(User::factory() { username: "ada" }).await?;
    create!(Post::factory() { user_id: author.id, title: "Reported post", slug: "reported-post" }).await
}

async fn report(reporter: &User, kind: ReportableType, id: u64) -> laravel::Result<Report> {
    create!(Report {
        reporter_id: reporter.id,
        reportable_type: kind,
        reportable_id: id,
        reason: app::models::ReportReason::Spam,
    })
    .await
}

fn with_discord() -> Application {
    app::testing::configure()
        .with_env("DISCORD_WEBHOOK_URL", "https://discord.test/webhook")
        .create()
}

#[laravel::test(app = with_discord)]
async fn a_member_reports_a_post_once(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let reader = User::factory().create().await?;
    let discord = client::fake();
    let id = post.id.to_string();
    let form = [
        ("reportable_type", "post"),
        ("reportable_id", id.as_str()),
        ("reason", "spam"),
        ("details", "Selling things"),
    ];

    app.post("/reports")
        .acting_as(&reader)
        .from("/posts/reported-post")
        .form(form)
        .await
        .assert_redirect_to("/posts/reported-post");
    app.assert_database_has(
        "rust_reports",
        json!({ "reporter_id": reader.id, "reportable_type": "post", "reportable_id": post.id, "reason": "spam" }),
    )
    .await;
    discord.assert_sent(|request| request.url().starts_with("https://discord.test/webhook"));
    discord.assert_sent_count(1);

    app.post("/reports")
        .acting_as(&reader)
        .from("/posts/reported-post")
        .form(form)
        .await
        .assert_redirect_back_with_errors(&["reason"]);
    app.assert_database_count("rust_reports", 1).await;

    app.post("/reports").form(form).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn nobody_reports_what_they_cannot_see(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let draft = create!(Post::factory().draft() { user_id: author.id }).await?;
    let id = draft.id.to_string();

    app.post("/reports")
        .acting_as(&User::factory().create().await?)
        .form([
            ("reportable_type", "post"),
            ("reportable_id", id.as_str()),
            ("reason", "spam"),
        ])
        .await
        .assert_not_found();
    app.assert_database_count("rust_reports", 0).await;

    Ok(())
}

#[laravel::test]
async fn members_cannot_reach_the_moderation_screens(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let member = User::factory().create().await?;
    let report = report(&member, ReportableType::Post, post.id).await?;

    for url in ["/admin/reports", "/admin/posts", "/admin/comments"] {
        app.get(url).acting_as(&member).await.assert_forbidden();
    }
    app.put(format!("/admin/reports/{}", report.id))
        .acting_as(&member)
        .form([("action", "delete")])
        .await
        .assert_forbidden();
    app.delete(format!("/admin/posts/{}", post.id))
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.assert_model_exists(&post).await;

    Ok(())
}

#[laravel::test]
async fn the_queue_lists_open_reports_with_what_they_point_at(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let reader = create!(User::factory() { name: "Grace Hopper" }).await?;
    let comment = create!(PostComment::factory() { post_id: post.id, body: "Buy **cheap** pills" }).await?;
    report(&reader, ReportableType::Post, post.id).await?;
    report(&reader, ReportableType::Comment, comment.id).await?;
    let admin = User::factory().admin().create().await?;

    app.get("/admin/reports")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/reports/Index")
        .has_count("reports.data", 2)
        .equals("reports.data.0.kind", "post")
        .equals("reports.data.0.target", "Reported post")
        .equals("reports.data.0.reporter", "Grace Hopper")
        .equals("reports.data.1.target", "Buy cheap pills");

    app.get("/admin/reports?status=resolved")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("reports.data", 0);

    Ok(())
}

#[laravel::test]
async fn hiding_a_reported_post_closes_every_report_on_it(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let first = report(&User::factory().create().await?, ReportableType::Post, post.id).await?;
    let second = report(&User::factory().create().await?, ReportableType::Post, post.id).await?;
    let admin = User::factory().admin().create().await?;

    app.put(format!("/admin/reports/{}", first.id))
        .acting_as(&admin)
        .from("/admin/reports")
        .form([("action", "hide")])
        .await
        .assert_redirect_to("/admin/reports");

    assert!(Post::find_or_fail(post.id).await?.is_hidden());
    for report in [&first, &second] {
        let report = Report::find_or_fail(report.id).await?;
        assert_eq!(report.resolution, Some(Resolution::Hidden));
        assert_eq!(report.resolved_by, Some(admin.id));
    }
    app.get("/posts/reported-post").await.assert_not_found();
    app.get("/posts").await.assert_dont_see("Reported post");

    // Unhiding from the posts screen brings it back.
    app.put(format!("/admin/posts/{}", post.id))
        .acting_as(&admin)
        .form([("hidden", "0")])
        .await
        .assert_redirect();
    app.get("/posts/reported-post").await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn dismissing_a_report_leaves_the_post_alone(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let report = report(&User::factory().create().await?, ReportableType::Post, post.id).await?;

    app.put(format!("/admin/reports/{}", report.id))
        .acting_as(&User::factory().admin().create().await?)
        .form([("action", "dismiss")])
        .await
        .assert_redirect();

    assert_eq!(
        Report::find_or_fail(report.id).await?.resolution,
        Some(Resolution::Dismissed)
    );
    app.get("/posts/reported-post").await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn deleting_a_reported_comment_removes_it(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let comment = create!(PostComment::factory() { post_id: post.id, body: "Spam spam spam" }).await?;
    let report = report(&User::factory().create().await?, ReportableType::Comment, comment.id).await?;

    app.put(format!("/admin/reports/{}", report.id))
        .acting_as(&User::factory().admin().create().await?)
        .form([("action", "delete")])
        .await
        .assert_redirect();

    app.assert_model_missing(&comment).await;
    assert_eq!(
        Report::find_or_fail(report.id).await?.resolution,
        Some(Resolution::Deleted)
    );
    app.get("/posts/reported-post").await.assert_dont_see("Spam spam spam");

    Ok(())
}

#[laravel::test]
async fn a_hidden_comment_shows_a_placeholder(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let comment = create!(PostComment::factory() { post_id: post.id, body: "Rude remark" }).await?;
    let admin = User::factory().admin().create().await?;

    app.put(format!("/admin/comments/{}", comment.id))
        .acting_as(&admin)
        .form([("hidden", "1")])
        .await
        .assert_redirect();

    app.get("/posts/reported-post")
        .await
        .assert_dont_see("Rude remark")
        .assert_see("This comment was hidden by a moderator.");

    app.get("/admin/comments")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/comments/Index")
        .equals("comments.data.0.hidden", true);

    Ok(())
}

#[laravel::test]
async fn moderators_delete_a_post_from_the_posts_screen(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let admin = User::factory().admin().create().await?;

    app.get("/admin/posts")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/posts/Index")
        .equals("posts.data.0.title", "Reported post");

    app.delete(format!("/admin/posts/{}", post.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.assert_model_missing(&post).await;

    Ok(())
}
