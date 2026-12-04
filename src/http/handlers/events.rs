//! The events list and an event's page: the PHP app's `EventsIndex` and `EventDetail` Livewire
//! components. The RSVP form posts to `event_rsvps`, and the account offer after it to
//! `event_accounts`.

use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::view::{Html, View};
use serde::{Deserialize, Serialize};

use crate::models::{Meetup, MeetupScheduleItem, Rsvp, User};

pub async fn index() -> laravel::Result<View> {
    let upcoming = cards(
        Meetup::query()
            .filter(Meetup::is_published() & Meetup::is_upcoming())
            .order_by(Meetup::starts_at.asc()),
    )
    .await?;
    let past = cards(
        Meetup::query()
            .filter(Meetup::is_published() & Meetup::is_past())
            .order_by(Meetup::starts_at.desc()),
    )
    .await?;

    let cities = upcoming
        .iter()
        .map(|meetup| meetup.location.as_str())
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let going: usize = upcoming.iter().map(|meetup| meetup.going).sum();
    let next_event = match upcoming.first() {
        Some(meetup) if meetup.in_progress => "happening now".to_owned(),
        Some(meetup) => meetup.starts.clone(),
        None => "—".to_owned(),
    };

    Ok(view(
        "events.index",
        data! {
            title => "events · 518.codes",
            total_events => upcoming.len(),
            total_cities => cities,
            going,
            next_event,
            months => by_month(upcoming),
            past_months => by_month(past),
        },
    ))
}

pub async fn show(auth: Auth<User>, session: Session, Params(slug): Params<String>) -> laravel::Result<View> {
    // Tags and RSVPs come in the database's order, without an ORDER BY, as the PHP app loads them...
    let mut meetup = published(&slug)
        .with((
            Meetup::tags,
            Meetup::rsvps.with(Rsvp::user),
            Meetup::schedule_items,
            Meetup::images,
        ))
        .first_or_fail()
        .await?;
    meetup.schedule_items.sort_by_key(|item| (item.order, item.id));
    meetup.images.sort_by_key(|image| (image.order, image.id));

    let user = auth.user().await?;
    let rsvpd = session.get::<u64>(RSVPD) == Some(meetup.id);
    let pending: Option<PendingAccount> = session.get(PENDING_ACCOUNT);
    let show_password_prompt = rsvpd && pending.is_some_and(|pending| pending.meetup_id == meetup.id);
    if !show_password_prompt {
        session.forget(PENDING_ACCOUNT);
    }

    let mut images = Vec::with_capacity(meetup.images.len());
    for image in meetup.images.iter() {
        images.push(Photo {
            url: image.url().await?,
            alt: image.alt.clone().unwrap_or_else(|| meetup.title.clone()),
        });
    }
    let roster: Vec<_> = meetup
        .rsvps
        .iter()
        .take(ROSTER_SIZE)
        .enumerate()
        .map(Attendee::new)
        .collect();
    let page = EventPage {
        title: format!("{} · 518.codes", meetup.title),
        description: meetup.plain_description().limit(200),
        rsvpd,
        show_password_prompt,
        name: user.as_ref().map(|user| user.name.clone()),
        meetup: EventDetail {
            slug: meetup.slug.clone(),
            title: meetup.title.clone(),
            tags: meetup.tags.iter().map(|tag| tag.name.clone()).collect(),
            weekday: meetup.starts_at.format("%a"),
            date: meetup.starts_at.format("%b %-d, %Y"),
            time: meetup.starts_at.format(TIME),
            end_time: meetup.ends_at.map(|ends_at| ends_at.format(TIME)),
            location: meetup.location.clone(),
            going: meetup.rsvps.len(),
            has_what_to_expect: meetup.what_to_expect.as_deref().is_some_and(|html| !html.is_empty()),
            schedule: meetup.schedule_items.to_vec(),
            images,
            roster,
            overflow: meetup.rsvps.len().saturating_sub(ROSTER_SIZE),
        },
    };

    // The rich editor's HTML, rendered as written, as the PHP view's `{!! !!}` does.
    let description = Html::raw(meetup.description.clone());
    let what_to_expect = Html::raw(meetup.what_to_expect.clone().unwrap_or_default());

    Ok(view("events.show", page)
        .with_html("description_html", description)
        .with_html("what_to_expect_html", what_to_expect))
}

/// A published meetup by its slug; drafts and cancelled meetups are 404s.
pub fn published(slug: &str) -> laravel::db::Builder<Meetup> {
    Meetup::query().filter(Meetup::is_published() & Meetup::slug.eq(slug))
}

/// The session key holding the ID of the meetup the visitor just RSVP'd to, flashed for the page
/// the RSVP redirects to.
pub const RSVPD: &str = "events.rsvpd";

/// The session key holding a guest's RSVP while the page offers to save it as an account.
pub const PENDING_ACCOUNT: &str = "events.pending_account";

/// A guest's RSVP that the event page offers to turn into an account.
#[derive(Serialize, Deserialize)]
pub struct PendingAccount {
    pub meetup_id: u64,
    pub name: String,
    pub email: String,
}

/// PHP's `g:i a`.
pub const TIME: &str = "%-I:%M %P";

const ROSTER_SIZE: usize = 20;

#[derive(Serialize)]
struct EventPage {
    title: String,
    description: String,
    rsvpd: bool,
    show_password_prompt: bool,
    /// The logged-in member's name; guests type theirs.
    name: Option<String>,
    meetup: EventDetail,
}

#[derive(Serialize)]
struct EventDetail {
    slug: String,
    title: String,
    tags: Vec<String>,
    weekday: String,
    date: String,
    time: String,
    end_time: Option<String>,
    location: String,
    going: usize,
    has_what_to_expect: bool,
    schedule: Vec<MeetupScheduleItem>,
    images: Vec<Photo>,
    roster: Vec<Attendee>,
    overflow: usize,
}

#[derive(Serialize)]
struct Photo {
    url: String,
    alt: String,
}

/// A row of the "who's going" roster.
#[derive(Serialize)]
struct Attendee {
    number: String,
    initials: String,
    name: String,
    username: Option<String>,
    joined: String,
}

impl Attendee {
    fn new((index, rsvp): (usize, &Rsvp)) -> Self {
        Self {
            number: format!("{:02}", index + 1),
            initials: initials(&rsvp.name),
            name: rsvp.name.clone(),
            username: rsvp.user.as_ref().and_then(|user| user.username.clone()),
            joined: rsvp.created_at.diff_for_humans(),
        }
    }
}

/// The first letter of the name and of the part after its first space, as the PHP view's
/// `substr`/`strstr` pair takes them.
fn initials(name: &str) -> String {
    let first = name.chars().next();
    let second = name.split_once(' ').and_then(|(_, rest)| rest.chars().next());
    first
        .into_iter()
        .chain(second)
        .map(|letter| letter.to_ascii_uppercase())
        .collect()
}

/// A meetup as the events list and the home page show it, formatted as the PHP views format it.
#[derive(Serialize)]
pub struct MeetupCard {
    pub slug: String,
    pub title: String,
    pub location: String,
    /// `d`, `M`, and `D`, the last two in capitals.
    pub day: String,
    pub month: String,
    pub weekday: String,
    /// `D, M j`.
    pub date: String,
    pub time: String,
    pub end_time: Option<String>,
    /// `M j` in capitals, for the home page's ticker.
    pub ticker_date: String,
    /// `F Y` in capitals, the events list's month heading.
    pub month_heading: String,
    /// Carbon's `diffForHumans()`, such as "2 days from now".
    pub starts: String,
    pub in_progress: bool,
    /// The description as plain text, cut to 200 characters.
    pub teaser: String,
    pub tags: Vec<String>,
    pub going: usize,
}

impl MeetupCard {
    fn new(meetup: &Meetup) -> Self {
        Self {
            slug: meetup.slug.clone(),
            title: meetup.title.clone(),
            location: meetup.location.clone(),
            day: meetup.starts_at.format("%d"),
            month: meetup.starts_at.format("%b").to_ascii_uppercase(),
            weekday: meetup.starts_at.format("%a").to_ascii_uppercase(),
            date: meetup.starts_at.format("%a, %b %-d"),
            time: meetup.starts_at.format(TIME),
            end_time: meetup.ends_at.map(|ends_at| ends_at.format(TIME)),
            ticker_date: meetup.starts_at.format("%b %-d").to_ascii_uppercase(),
            month_heading: meetup.starts_at.format("%B %Y").to_ascii_uppercase(),
            starts: meetup.starts_at.diff_for_humans(),
            in_progress: meetup.is_in_progress(),
            teaser: meetup.plain_description().limit(200),
            tags: meetup.tags.iter().map(|tag| tag.name.clone()).collect(),
            going: meetup.rsvps.len(),
        }
    }
}

/// The meetups of a query with their tags and RSVPs, as cards.
pub async fn cards(query: laravel::db::Builder<Meetup>) -> laravel::Result<Vec<MeetupCard>> {
    let meetups = query.with((Meetup::tags, Meetup::rsvps)).get().await?;

    Ok(meetups.iter().map(MeetupCard::new).collect())
}

#[derive(Serialize)]
struct Month {
    heading: String,
    meetups: Vec<MeetupCard>,
}

/// Consecutive meetups grouped under their month, in the order the query returned them.
fn by_month(meetups: Vec<MeetupCard>) -> Vec<Month> {
    let mut months: Vec<Month> = Vec::new();
    for meetup in meetups {
        match months.last_mut() {
            Some(month) if month.heading == meetup.month_heading => month.meetups.push(meetup),
            _ => months.push(Month {
                heading: meetup.month_heading.clone(),
                meetups: vec![meetup],
            }),
        }
    }
    months
}
