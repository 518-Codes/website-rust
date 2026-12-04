//! Proposing an event: the PHP app's `HostEvent` Livewire component. A proposal becomes a draft
//! meetup for the organizers to review, and `HostEventSubmitted` tells them about it.

use laravel::model::create;
use laravel::prelude::*;
use laravel::time::civil;
use laravel::validation::{Field, RuleError, ValidationRule};
use laravel::view::View;

use crate::events::HostEventSubmitted;
use crate::models::{LocalDateTime, Meetup, MeetupStatus, zone};

/// The session key flashed with the proposal's contact email, which the thank-you shows.
const SUBMITTED: &str = "host.submitted";

#[laravel::input]
#[validate(anyone)]
pub struct Proposal {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(required, max_length(255))]
    location: String,
    /// A `datetime-local` value, such as `2026-12-10T18:30`, in the Capital Region's time.
    #[validate(required, AfterToday)]
    proposed_date: String,
    #[validate(required, max_length(2000))]
    description: String,
    #[validate(required, email, max_length(255))]
    contact_email: String,
}

pub async fn create(session: Session) -> View {
    let submitted: Option<String> = session.get(SUBMITTED);

    view(
        "host",
        data! {
            title => "host an event · 518.codes",
            submitted,
        },
    )
}

pub async fn store(Valid(proposal): Valid<Proposal>) -> laravel::Result<Redirect> {
    let starts_at = parse_local(&proposal.proposed_date).or_abort(422)?;

    let meetup = create!(Meetup {
        title: proposal.title.clone(),
        slug: format!("{}-{}", proposal.title.ascii().slug(), laravel::str::random(5)),
        description: proposal.description,
        location: proposal.location,
        starts_at: LocalDateTime(starts_at),
        status: MeetupStatus::Draft,
        contact_email: Some(proposal.contact_email.clone()),
        created_at: LocalDateTime::now(),
        updated_at: LocalDateTime::now(),
    })
    .await?;

    HostEventSubmitted { meetup }.dispatch().await?;

    Ok(Redirect::to("/host").with(SUBMITTED, proposal.contact_email))
}

/// PHP's `date|after:today`: a date or date and time later than the start of today in the
/// Capital Region, so an evening later today passes.
pub struct AfterToday;

impl ValidationRule for AfterToday {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.and_then(|value| value.as_str()).and_then(parse_local) else {
            return Err(field.reject("The :attribute field must be a valid date."));
        };
        let today = laravel::now()
            .with_time_zone(zone())
            .date()
            .to_datetime(civil::Time::midnight());

        if value > today {
            Ok(())
        } else {
            Err(field.reject("The :attribute field must be a date after today."))
        }
    }
}

/// A wall-clock date and time as a `datetime-local` input sends it, or a date alone (midnight).
fn parse_local(value: &str) -> Option<civil::DateTime> {
    value.parse::<civil::DateTime>().ok().or_else(|| {
        value
            .parse::<civil::Date>()
            .ok()
            .map(|date| date.to_datetime(civil::Time::midnight()))
    })
}
