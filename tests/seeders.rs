//! The seeders ported from the PHP app: `TeamSeeder` and `MockMapEventsSeeder`.

use app::models::{Meetup, User};
use app::seeders;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_team_seeder_makes_the_organizers_admins_and_can_run_again(app: Application) -> laravel::Result<()> {
    let garret = create!(User::factory() { email: "garret@518.codes" }).await?;
    assert!(!garret.is_admin);

    app.seed(seeders::team).await;
    app.seed(seeders::team).await;

    let organizers = User::query()
        .filter(User::is_admin.eq(true))
        .order_by(User::username)
        .get()
        .await?;
    let usernames: Vec<_> = organizers
        .iter()
        .filter_map(|organizer| organizer.username.as_deref())
        .collect();
    assert_eq!(usernames, ["frank", "garret", "luigi"]);
    assert_eq!(User::query().count().await?, 3);

    Ok(())
}

#[laravel::test]
async fn the_mock_map_seeder_scatters_31_days_of_events_and_replaces_its_own_set(
    app: Application,
) -> laravel::Result<()> {
    let other = Meetup::factory().create().await?;

    app.seed(seeders::mock_map_events).await;
    app.seed(seeders::mock_map_events).await;

    let mocks = Meetup::query()
        .filter(Meetup::slug.like("mock-map-event-%"))
        .order_by(Meetup::id)
        .get()
        .await?;
    assert_eq!(mocks.len(), 31);
    assert_eq!(mocks[0].title, "Mock Meetup +1d");
    assert_eq!(mocks[0].location, "Corridor stop #1, NY");
    assert_eq!(mocks[0].starts_at.format("%H:%M"), "18:30");

    let washington_park: Vec<_> = mocks
        .iter()
        .filter(|meetup| meetup.location == "Washington Park, Albany, NY")
        .map(|meetup| meetup.slug.as_str())
        .collect();
    assert_eq!(
        washington_park,
        ["mock-map-event-2", "mock-map-event-5", "mock-map-event-20"]
    );

    // Day 1: golden-ratio fraction .6180339887 of the corridor's 40.55 to 43.2 latitude span, 1/pi of its 0.9 degree longitude span.
    assert_eq!(mocks[0].latitude.as_ref().unwrap().to_string(), "42.1877901");
    assert_eq!(mocks[0].longitude.as_ref().unwrap().to_string(), "-74.0135211");
    assert!(Meetup::find(other.id).await?.is_some());

    Ok(())
}
