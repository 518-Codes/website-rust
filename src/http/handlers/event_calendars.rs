//! An event's calendar file: the PHP app's `IcsController`, byte for byte.

use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};

use crate::http::handlers::events;

pub async fn show(Params(slug): Params<String>) -> laravel::Result<Response> {
    let meetup = events::published(&slug).first_or_fail().await?;

    let starts_at = meetup.starts_at.timestamp();
    // The PHP calendar file gives a meetup without an end time two hours, not the site's three...
    let ends_at = match meetup.ends_at {
        Some(ends_at) => ends_at.timestamp(),
        None => meetup.starts_at.zoned().checked_add(2.hours())?.timestamp(),
    };
    let url = laravel::url::to(&format!("/events/{}", meetup.slug));

    let ics = [
        "BEGIN:VCALENDAR".to_owned(),
        "VERSION:2.0".to_owned(),
        "PRODID:-//518.codes//EN".to_owned(),
        "CALSCALE:GREGORIAN".to_owned(),
        "METHOD:PUBLISH".to_owned(),
        "BEGIN:VEVENT".to_owned(),
        format!("UID:{}@518.codes", meetup.id),
        format!("DTSTAMP:{}", utc(laravel::now().timestamp())),
        format!("DTSTART:{}", utc(starts_at)),
        format!("DTEND:{}", utc(ends_at)),
        format!("SUMMARY:{}", escape(&meetup.title)),
        format!("LOCATION:{}", escape(&meetup.location)),
        format!("DESCRIPTION:{}", escape(&meetup.plain_description())),
        format!("URL:{url}"),
        "END:VEVENT".to_owned(),
        "END:VCALENDAR".to_owned(),
    ]
    .join("\r\n");

    Ok(ics
        .with_headers([
            ("content-type", "text/calendar; charset=utf-8".to_owned()),
            (
                "content-disposition",
                format!("attachment; filename=\"{}.ics\"", meetup.slug),
            ),
        ])
        .into_response())
}

fn utc(moment: Timestamp) -> String {
    moment.strftime("%Y%m%dT%H%M%SZ").to_string()
}

/// The PHP controller's `str_replace`, which replaces each search in turn, so the backslashes it
/// adds before commas and semicolons are doubled by its last replacement.
fn escape(value: &str) -> String {
    [
        ("\r\n", "\\n"),
        ("\n", "\\n"),
        ("\r", "\\n"),
        (",", "\\,"),
        (";", "\\;"),
        ("\\", "\\\\"),
    ]
    .into_iter()
    .fold(value.to_owned(), |value, (search, replace)| {
        value.replace(search, replace)
    })
}
