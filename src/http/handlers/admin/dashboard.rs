//! Filament's dashboard: the account widget, `StatsOverview`, and `DraftMeetupsWidget`.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use super::table::{self, TableQuery};
use crate::models::{Meetup, MeetupStatus, Rsvp};

#[derive(Serialize)]
struct Stats {
    published: u64,
    upcoming: u64,
    rsvps: u64,
    drafts: u64,
}

#[derive(Serialize)]
struct DraftRow {
    id: u64,
    title: String,
    contact_email: Option<String>,
    location: String,
    starts_at: String,
    submitted: String,
}

pub async fn show(Query(query): Query<TableQuery>) -> laravel::Result<Page> {
    let stats = Stats {
        published: Meetup::query().filter(Meetup::is_published()).count().await?,
        upcoming: Meetup::query()
            .filter(Meetup::is_published() & Meetup::is_upcoming())
            .count()
            .await?,
        rsvps: Rsvp::query().count().await?,
        drafts: Meetup::query().filter(is_draft()).count().await?,
    };

    let mut drafts = Meetup::query().filter(is_draft());
    if let Some(search) = query.search() {
        drafts = drafts.filter(Meetup::title.contains(search) | Meetup::contact_email.contains(search));
    }
    drafts = match query.sort(&["title", "starts_at", "created_at"]) {
        Some(("title", desc)) => drafts.order_by(if desc {
            Meetup::title.desc()
        } else {
            Meetup::title.asc()
        }),
        Some(("starts_at", desc)) => drafts.order_by(if desc {
            Meetup::starts_at.desc()
        } else {
            Meetup::starts_at.asc()
        }),
        Some((_, desc)) => drafts.order_by(if desc {
            Meetup::created_at.desc()
        } else {
            Meetup::created_at.asc()
        }),
        None => drafts.order_by(Meetup::created_at.desc()),
    };
    let drafts = drafts
        .order_by(Meetup::id)
        .paginate(query.per_page())
        .await?
        .with_query_string()
        .map(|meetup| DraftRow {
            id: meetup.id,
            title: meetup.title,
            contact_email: meetup.contact_email,
            location: limit(&meetup.location, 40),
            starts_at: table::date_time(meetup.starts_at),
            submitted: table::since(meetup.created_at),
        });

    Ok(inertia::render(
        "admin/Dashboard",
        props! { stats, drafts, table => query },
    ))
}

fn is_draft() -> laravel::db::Condition {
    Meetup::status.eq(MeetupStatus::Draft)
}

/// Laravel's `Str::limit`: the first `characters` characters and `...` when there are more.
fn limit(text: &str, characters: usize) -> String {
    match text.char_indices().nth(characters) {
        Some((end, _)) => format!("{}...", text[..end].trim_end()),
        None => text.to_owned(),
    }
}
