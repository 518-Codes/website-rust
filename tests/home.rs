//! The home page: the PHP app's welcome tests in EventsIndexTest, SiteCopyTest, MetaTagsTest,
//! and MetaAssetsTest.

use app::models::{LocalDateTime, Meetup};
use laravel::model::create;
use laravel::testing::prelude::*;

fn hours_from_now(hours: i64) -> LocalDateTime {
    laravel::now().checked_add(hours.hours()).unwrap().into()
}

#[laravel::test]
async fn the_home_page_features_an_in_progress_event_as_happening_now(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    create!(Meetup::factory() {
        title: "Currently Running Meetup",
        starts_at: hours_from_now(-7),
        ends_at: Some(hours_from_now(5)),
    })
    .await?;
    create!(Meetup::factory() {
        title: "Finished Meetup Title",
        starts_at: hours_from_now(-24),
        ends_at: Some(hours_from_now(-22)),
    })
    .await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_see("Currently Running Meetup")
        .assert_see("HAPPENING NOW")
        .assert_see("happening now")
        .assert_dont_see("NEXT UP")
        .assert_dont_see("AGO")
        .assert_dont_see("Finished Meetup Title");

    Ok(())
}

#[laravel::test]
async fn the_home_page_counts_down_to_the_next_event(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    create!(Meetup::factory() {
        title: "Not Started Yet Meetup",
        description: "<p>Have a project you&#039;re working on?</p><p></p>",
        starts_at: hours_from_now(24 * 3),
        ends_at: Some(hours_from_now(24 * 3 + 2)),
    })
    .await?;
    create!(Meetup::factory() {
        title: "Later Meetup",
        starts_at: hours_from_now(24 * 10),
        ends_at: None,
    })
    .await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_see("NEXT UP · 3 DAYS FROM NOW")
        .assert_see("3 days from now")
        .assert_dont_see("HAPPENING NOW")
        .assert_see("Have a project you're working on?")
        .assert_dont_see_html("&lt;p&gt;")
        .assert_dont_see_html("&amp;#039;")
        .assert_see("the regulars")
        .assert_dont_see("a typical night")
        .assert_see_in_order(&["NOT STARTED YET MEETUP · ", "LATER MEETUP · "])
        .assert_see_in_order(&["on the calendar", "Later Meetup", "0 going →"]);

    Ok(())
}

#[laravel::test]
async fn the_home_page_tells_the_real_story(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_see("Startup Tech Valley")
        .assert_see_html(r#"href="https://51eat.co""#)
        .assert_see_html(r#"href="https://premo.cloud""#)
        .assert_see_html(r#"href="https://matrangacode.works""#)
        .assert_see("Ben Clouser")
        .assert_see_html(r#"<div class="founder-avatar" aria-hidden="true">BC</div>"#)
        .assert_see_html(r#"href="https://toradex.com""#)
        .assert_see_in_order(&["Albany", "Troy", "Schenectady", "Saratoga Springs"])
        .assert_dont_see("brewery")
        .assert_dont_see("Postgres meetup")
        .assert_dont_see("Delmar")
        .assert_dont_see("Cohoes")
        .assert_dont_see("cities reached")
        .assert_dont_see("events hosted")
        .assert_see("Nothing on the calendar yet.")
        .assert_see("JOIN DISCORD")
        .assert_see("https://discord.gg/BRwqYghkgZ")
        .assert_dont_see("SUBSCRIBE")
        .assert_dont_see("weekly digest")
        .assert_see(&laravel::url::to("/code-of-conduct"));
}

#[laravel::test]
async fn the_home_page_has_favicons_and_open_graph_tags(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_see_html(r#"rel="icon""#)
        .assert_see_html("/favicon.svg")
        .assert_see_html(r#"rel="apple-touch-icon""#)
        .assert_see_html("/site.webmanifest")
        .assert_see_html(r#"name="theme-color""#)
        .assert_see_html(r#"property="og:title""#)
        .assert_see_html(r#"property="og:image""#)
        .assert_see(&laravel::url::to("/og-image.png"))
        .assert_see_html(r#"name="twitter:card""#)
        .assert_see("summary_large_image")
        .assert_see("518.codes — Upstate NY Developer Group")
        .assert_dont_see_html("twitter:site")
        .assert_dont_see_html("twitter:creator");
}

#[test]
fn the_favicons_and_social_image_are_in_the_web_root() {
    let public = concat!(env!("CARGO_MANIFEST_DIR"), "/public");
    for file in [
        "favicon.ico",
        "favicon.svg",
        "favicon-16.png",
        "favicon-32.png",
        "favicon-48.png",
        "apple-touch-icon.png",
        "icon-192.png",
        "icon-512.png",
        "og-image.png",
        "site.webmanifest",
    ] {
        assert!(
            std::path::Path::new(public).join(file).exists(),
            "missing public/{file}"
        );
    }
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{public}/site.webmanifest")).unwrap()).unwrap();
    assert_eq!(manifest["short_name"], "518.codes");
}
