//! Signing up for the ski trip, which needs no account.

use laravel::model::create;
use laravel::notification;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::ski_trip::{CalendarLink, Confirmation, SIGNED_UP};
use crate::mail::SkiTripSignupEmail;
use crate::models::{CarpoolRole, Community, LessonSlot, ParticipationTier, SkiTrip, SkiTripSignup, TripDate};
use crate::notifications::{Guest, SkiTripSignedUp};

#[laravel::input]
#[validate(anyone)]
pub struct SignupForm {
    #[validate(required, max_length(100), label = "full name")]
    name: String,
    #[validate(required, email, max_length(255), label = "email address")]
    #[transform(lowercase)]
    email: String,
    #[validate(max_length(30), label = "phone number")]
    phone: Option<String>,
    #[validate(max_length(100))]
    discord_handle: Option<String>,
    community: Option<Community>,
    #[serde(default)]
    #[validate(required.message("Pick at least one date you can make."))]
    dates: Vec<TripDate>,
    #[validate(label = "participation tier")]
    tier: ParticipationTier,
    lesson_slot: Option<LessonSlot>,
    carpool_role: CarpoolRole,
    #[validate(required_if(carpool_role, "driver"), between(1, 6), label = "open passenger seats")]
    carpool_seats: Option<u32>,
    #[serde(default)]
    carries_gear: bool,
    #[validate(
        required_unless(carpool_role, "solo"),
        max_length(100),
        label = "pickup or departure area"
    )]
    departure_area: Option<String>,
    #[validate(max_length(500))]
    notes: Option<String>,
    /// A hidden field that only bots fill in.
    #[validate(prohibited.message("Leave the hidden website field blank, then submit again."))]
    website: Option<String>,
}

/// Saves the sign-up, replacing an earlier one with the same email, and emails a confirmation.
/// Answers to questions the form hides for this tier or carpool role are dropped.
pub async fn store(Valid(form): Valid<SignupForm>) -> laravel::Result<Redirect> {
    let trip = SkiTrip::current().await?;
    let open_dates = trip.open_dates();
    if open_dates.is_empty() {
        return Ok(Redirect::to(SkiTrip::PATH));
    }
    let attends = |date| form.dates.contains(&date) && open_dates.contains(&date);
    let (attends_primary, attends_backup) = (attends(TripDate::Primary), attends(TripDate::Backup));
    if !attends_primary && !attends_backup {
        invalid!(dates => "That date is off. Pick one that's still planned.");
    }

    let is_driver = form.carpool_role == CarpoolRole::Driver;
    let signup = SkiTripSignup::update_or_create(
        SkiTripSignup::ski_trip_id.eq(trip.id) & SkiTripSignup::email.eq(&form.email),
        create!(SkiTripSignup {
            name: form.name,
            phone: form.phone,
            discord_handle: form.discord_handle,
            community: form.community,
            attends_primary,
            attends_backup,
            tier: form.tier,
            lesson_slot: form.lesson_slot.filter(|_| form.tier == ParticipationTier::FirstTimer),
            carpool_role: form.carpool_role,
            carpool_seats: form.carpool_seats.filter(|_| is_driver),
            carries_gear: is_driver && form.carries_gear,
            departure_area: form.departure_area.filter(|_| form.carpool_role != CarpoolRole::Solo),
            notes: form.notes,
            ..
        }),
    )
    .await?;

    let answers = signup.answers();
    let guest = Guest {
        name: signup.name.clone(),
        email: signup.email.clone(),
    };
    let email = SkiTripSignupEmail {
        name: signup.name.clone(),
        status: trip.banner().to_owned(),
        answers: answers.clone(),
    };
    notification::to(&guest).queue(SkiTripSignedUp { email }).await?;

    let confirmation = Confirmation {
        calendar: signup
            .dates()
            .into_iter()
            .map(|date| CalendarLink::new(date, &trip))
            .collect(),
        name: signup.name,
        email: signup.email,
        answers,
    };

    Ok(Redirect::to(SkiTrip::PATH).with(SIGNED_UP, confirmation))
}
