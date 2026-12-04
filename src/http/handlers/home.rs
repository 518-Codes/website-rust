use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::http::handlers::events::{self, MeetupCard};
use crate::models::{Meetup, Rsvp, zone};

/// The PHP app's `/` route and welcome view: the next meetup, the rest of the calendar, and the
/// community's numbers.
pub async fn show() -> laravel::Result<View> {
    let mut meetups = events::cards(
        Meetup::query()
            .filter(Meetup::is_published() & Meetup::is_upcoming())
            .order_by(Meetup::starts_at.asc()),
    )
    .await?;
    let ticker = ticker(&meetups);
    let next_meetup = (!meetups.is_empty()).then(|| meetups.remove(0));

    Ok(view(
        "home",
        data! {
            ticker,
            next_meetup,
            upcoming_meetups => meetups,
            events_hosted => Meetup::query().filter(Meetup::is_published()).count().await?,
            rsvps_total => Rsvp::query().count().await?,
            now => laravel::now().with_time_zone(zone()).strftime("%Y-%m-%d · %H:%M %Z").to_string(),
        },
    ))
}

/// The banner that scrolls the next three meetups.
#[derive(Serialize)]
struct Ticker {
    text: String,
    duration: String,
}

fn ticker(meetups: &[MeetupCard]) -> Option<Ticker> {
    if meetups.is_empty() {
        return None;
    }
    let items: Vec<_> = meetups
        .iter()
        .take(3)
        .map(|meetup| {
            format!(
                "{} · {} · {}",
                meetup.title.to_ascii_uppercase(),
                meetup.ticker_date,
                meetup.location.to_ascii_uppercase()
            )
        })
        .collect();
    let line = format!("{}  /  ", items.join("  /  "));
    // PHP's `max(30, round(strlen($line) * 0.15))`, which counts bytes...
    let seconds = (line.len() as f64 * 0.15).round().max(30.0);

    Some(Ticker {
        text: line.repeat(3),
        duration: format!("{seconds}s"),
    })
}
