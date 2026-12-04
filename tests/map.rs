//! The region map: `/api/map-events`, the `/map` page, and the home page's region sandbox. Ports
//! of the PHP app's tests/Feature/MapEventsTest.php and RegionSandboxTest.php.

use app::models::{LocalDateTime, Meetup};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

fn at(offset: laravel::time::Span) -> LocalDateTime {
    laravel::now().checked_add(offset).unwrap().into()
}

fn decimal(value: &str) -> Option<Decimal> {
    value.parse().ok()
}

#[laravel::test]
async fn it_returns_published_upcoming_events_that_have_coordinates(app: Application) -> laravel::Result<()> {
    let shown = create!(Meetup::factory() {
        title: "Visible Event",
        slug: "visible-event",
        latitude: decimal("42.65"),
        longitude: decimal("-73.75"),
        starts_at: at(3.days()),
    })
    .await?;

    // Excluded: draft, past, and coordinate-less.
    create!(Meetup::factory().draft() { starts_at: at(2.days()) }).await?;
    create!(Meetup::factory() {
        starts_at: at(-1.days()),
        ends_at: Some(at((-21).hours())),
    })
    .await?;
    create!(Meetup::factory() {
        starts_at: at(1.days()),
        latitude: None::<Decimal>,
        longitude: None::<Decimal>,
    })
    .await?;

    let response = app.get("/api/map-events").header("accept", "application/json").await;

    response
        .assert_ok()
        .assert_json_count(1)
        .assert_json_path("0.slug", "visible-event")
        .assert_json_path("0.title", "Visible Event")
        .assert_json_path("0.lat", 42.65)
        .assert_json_path("0.lng", -73.75)
        .assert_json_path("0.starts_at", shown.starts_at.iso8601())
        .assert_json_path("0.url", laravel::url::to("/events/visible-event"));

    Ok(())
}

#[laravel::test]
async fn it_orders_events_soonest_first(app: Application) -> laravel::Result<()> {
    create!(Meetup::factory() { slug: "later", starts_at: at(10.days()) }).await?;
    create!(Meetup::factory() { slug: "sooner", starts_at: at(2.days()) }).await?;

    app.get("/api/map-events")
        .await
        .assert_ok()
        .assert_json_path("0.slug", "sooner")
        .assert_json_path("1.slug", "later");

    Ok(())
}

/// Like PHP's `json_encode`, whole coordinates have no fraction and slashes are escaped, so the
/// body is byte-for-byte what the PHP app sent.
#[laravel::test]
async fn it_encodes_the_events_as_the_php_app_did(app: Application) -> laravel::Result<()> {
    create!(Meetup::factory() {
        title: "Café night",
        slug: "cafe-night",
        location: "Albany",
        latitude: decimal("42.0000000"),
        longitude: decimal("-73.7520000"),
        starts_at: LocalDateTime("2027-07-04T18:30:00".parse()?),
        ends_at: None::<LocalDateTime>,
    })
    .await?;

    let body = app.get("/api/map-events").await.assert_ok().text();
    let url = laravel::url::to("/events/cafe-night").replace('/', "\\/");

    assert_eq!(
        body,
        format!(
            r#"[{{"slug":"cafe-night","title":"Caf\u00e9 night","location":"Albany","lat":42,"lng":-73.752,"starts_at":"2027-07-04T18:30:00-04:00","url":"{url}"}}]"#
        )
    );

    Ok(())
}

#[laravel::test]
async fn the_home_page_renders_the_region_sandbox_panel_shell(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_see_html("data-region-sandbox")
        .assert_see("capital-region.map")
        .assert_see_html("region-canvas")
        .assert_see_html("region-stage")
        .assert_see_html("region-sandbox/fallback.jpg")
        .assert_see_html("data-events-endpoint")
        .assert_see_html("/api/map-events");
}

#[test]
fn the_region_sandbox_static_assets_are_servable() {
    let public = concat!(env!("CARGO_MANIFEST_DIR"), "/public/region-sandbox");
    for file in [
        "heightmap.json",
        "features.json",
        "cities.json",
        "fallback.jpg",
        "corridor/manifest.json",
    ] {
        let path = format!("{public}/{file}");
        assert!(std::fs::metadata(&path).is_ok_and(|meta| meta.len() > 0), "{path}");
    }
}

#[laravel::test]
async fn the_map_page_wires_the_events_endpoint_and_controls(app: Application) {
    app.get("/map")
        .await
        .assert_ok()
        .assert_see_html("data-region-map")
        .assert_see_html("data-events-endpoint")
        .assert_see_html("/api/map-events")
        .assert_see_html("ctl-events")
        .assert_see_html("ctl-markerHorizon");
}
