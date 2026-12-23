//! The ski trip's page: the go/no-go banner, the logistics and prices, and the sign-up form, which
//! posts to `ski_trip_signups`.

use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::view::View;
use serde::{Deserialize, Serialize};

use crate::models::{Answer, CarpoolRole, Community, LessonSlot, ParticipationTier, SkiTrip, TripDate, User};

/// The session key flashed with the [`Confirmation`] for the page a sign-up redirects to.
pub const SIGNED_UP: &str = "ski_trip.signed_up";

pub async fn show(auth: Auth<User>, session: Session) -> laravel::Result<View> {
    let trip = SkiTrip::current().await?;
    let user = auth.user().await?;
    let confirmation: Option<Confirmation> = session.get(SIGNED_UP);

    Ok(view(
        "ski_trip",
        data! {
            title => format!("{} · 518.codes", SkiTrip::TITLE),
            description => "A day trip to Gore Mountain on Saturday, January 30, 2027, for all skill levels. Prices, schedule, carpools, and RSVP.",
            trip_title => SkiTrip::TITLE,
            path => SkiTrip::PATH,
            banner => trip.banner(),
            status => trip.status,
            is_go => trip.status.is_go(),
            headcount => trip.headcount().await?,
            planned_date => trip.planned_date().label(),
            open_dates => choices(&trip.open_dates(), date_label),
            tiers => ParticipationTier::ALL.map(|tier| TierChoice {
                value: tier,
                label: tier.label(),
                has_lesson: tier.has_lesson(),
            }),
            lesson_slots => choices(&LessonSlot::ALL, LessonSlot::label),
            carpool_roles => choices(&CarpoolRole::ALL, CarpoolRole::label),
            communities => choices(&Community::ALL, Community::label),
            name => user.as_ref().map(|user| user.name.clone()),
            email => user.as_ref().map(|user| user.email.clone()),
            confirmation,
        },
    ))
}

/// An option of a radio group, a select, or a filter.
#[derive(Serialize)]
pub struct Choice<T> {
    value: T,
    label: &'static str,
}

pub fn choices<T: Copy>(values: &[T], label: fn(T) -> &'static str) -> Vec<Choice<T>> {
    values
        .iter()
        .map(|&value| Choice {
            value,
            label: label(value),
        })
        .collect()
}

#[derive(Serialize)]
struct TierChoice {
    value: ParticipationTier,
    label: &'static str,
    has_lesson: bool,
}

fn date_label(date: TripDate) -> &'static str {
    match date {
        TripDate::Primary => "Sat, Jan 30 (primary)",
        TripDate::Backup => "Sat, Feb 6 (weather backup)",
    }
}

/// What the page shows once after a sign-up. It holds what was just submitted, so nobody can read
/// someone else's answers by signing up with their email.
#[derive(Serialize, Deserialize)]
pub struct Confirmation {
    pub name: String,
    pub email: String,
    pub answers: Vec<Answer>,
    pub calendar: Vec<CalendarLink>,
}

#[derive(Serialize, Deserialize)]
pub struct CalendarLink {
    label: String,
    url: String,
}

impl CalendarLink {
    /// A Google Calendar link for the day, from the carpools leaving to getting home. The backup date
    /// is a hold until the trip moves to it.
    pub fn new(date: TripDate, trip: &SkiTrip) -> Self {
        let is_hold = date != trip.planned_date();
        let title = if is_hold {
            format!("HOLD (weather backup): {}", SkiTrip::TITLE)
        } else {
            SkiTrip::TITLE.to_owned()
        };
        let day = date.date().strftime("%Y%m%d");
        let query = form_urlencoded::Serializer::new(String::new())
            .append_pair("action", "TEMPLATE")
            .append_pair("text", &title)
            .append_pair("dates", &format!("{day}T073000/{day}T183000"))
            .append_pair("ctz", "America/New_York")
            .append_pair(
                "location",
                "Gore Mountain, 793 Peaceful Valley Rd, North Creek, NY 12853",
            )
            .append_pair("details", &laravel::url::to(SkiTrip::PATH))
            .finish();

        Self {
            label: format!("{}{}", date.label(), if is_hold { " (hold)" } else { "" }),
            url: format!("https://calendar.google.com/calendar/render?{query}"),
        }
    }
}
