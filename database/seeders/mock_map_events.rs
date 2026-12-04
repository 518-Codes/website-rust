use laravel::db::seeder;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::time::ToSpan;

use crate::models::{LocalDateTime, Meetup, MeetupStatus, zone};

const SLUG_PREFIX: &str = "mock-map-event-";

// The corridor from Albany to New York City that `scripts/region-sandbox/config.ts` draws...
const MIN_LAT: f64 = 40.55;
const MAX_LAT: f64 = 43.2;
const MIN_LNG: f64 = -74.3;
const MAX_LNG: f64 = -73.4;

/// Days out that share one Albany venue, to test grouping and the "(+N more)" drill-in.
const CLUSTER_DAYS: [i64; 3] = [2, 5, 20];
const CLUSTER_LOCATION: &str = "Washington Park, Albany, NY";
const CLUSTER_LAT: f64 = 42.6586;
const CLUSTER_LNG: f64 = -73.7704;

/// The PHP app's `MockMapEventsSeeder`: one published meetup a day for the next 31 days, scattered
/// along the corridor, to exercise every marker threshold and the 30-day cutoff. Running it again
/// replaces the previous set.
#[seeder(without_events)]
pub async fn mock_map_events() -> laravel::Result<()> {
    Meetup::query()
        .filter(Meetup::slug.like(format!("{SLUG_PREFIX}%")))
        .delete()
        .await?;

    let today = laravel::now().with_time_zone(zone()).date();

    for day in 1..=31_i64 {
        let date = today.checked_add(day.days())?;
        let starts_at = LocalDateTime(date.at(18, 30, 0, 0));
        let ends_at = LocalDateTime(starts_at.0.checked_add(2.hours())?);
        let (lat, lng, location) = if CLUSTER_DAYS.contains(&day) {
            (CLUSTER_LAT, CLUSTER_LNG, CLUSTER_LOCATION.to_owned())
        } else {
            let (lat, lng) = scatter(day);
            (lat, lng, format!("Corridor stop #{day}, NY"))
        };

        create!(Meetup {
            title: format!("Mock Meetup +{day}d"),
            slug: format!("{SLUG_PREFIX}{day}"),
            description: format!(
                "Mock event {day} day(s) out, starting {}. Seeded for map marker testing.",
                starts_at.format("%a, %b %-d, %Y %-I:%M %p")
            ),
            location,
            latitude: coordinate(lat),
            longitude: coordinate(lng),
            starts_at,
            ends_at: Some(ends_at),
            status: MeetupStatus::Published,
        })
        .await?;
    }

    Ok(())
}

/// A point within the corridor for a day. Golden-ratio and 1/π steps keep successive days far
/// apart and the same day in the same place on every run.
fn scatter(day: i64) -> (f64, f64) {
    let day = day as f64;
    let lat_fraction = (day * 0.618_033_988_749_894_9).fract();
    let lng_fraction = (day * std::f64::consts::FRAC_1_PI).fract();

    (
        MIN_LAT + (MAX_LAT - MIN_LAT) * lat_fraction,
        MIN_LNG + (MAX_LNG - MIN_LNG) * lng_fraction,
    )
}

fn coordinate(value: f64) -> Option<Decimal> {
    format!("{value:.7}").parse().ok()
}
