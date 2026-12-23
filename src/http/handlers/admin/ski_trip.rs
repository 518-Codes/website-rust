//! The ski trip in the admin panel, on one page: the go/no-go status, the totals, and the sign-ups
//! with their filters and exports.

use laravel::db::Builder;
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use super::table::{self, Selection, TableQuery};
use crate::http::handlers::ski_trip::choices;
use crate::models::{
    AdminPolicy, CarpoolRole, Community, LessonSlot, ParticipationTier, SkiTrip, SkiTripSignup, SkiTripStatus, TripDate,
};

#[laravel::query]
#[derive(Serialize)]
pub struct SignupFilter {
    date: Option<TripDate>,
    tier: Option<ParticipationTier>,
    carpool_role: Option<CarpoolRole>,
}

#[derive(Serialize)]
struct TripFields {
    path: &'static str,
    status: SkiTripStatus,
    banner_message: Option<String>,
    planned_date: &'static str,
}

#[derive(Serialize)]
struct StatusOption {
    value: SkiTripStatus,
    label: &'static str,
    message: &'static str,
}

#[derive(Serialize)]
struct SignupRow {
    id: u64,
    name: String,
    email: String,
    phone: Option<String>,
    discord_handle: Option<String>,
    community: Option<&'static str>,
    dates: Vec<&'static str>,
    tier: &'static str,
    lesson_slot: Option<&'static str>,
    carpool_role: CarpoolRole,
    carpool_seats: Option<u32>,
    carries_gear: bool,
    departure_area: Option<String>,
    notes: Option<String>,
    created_at: String,
}

pub async fn show(Query(query): Query<TableQuery>, Query(filter): Query<SignupFilter>) -> laravel::Result<Page> {
    let trip = SkiTrip::current().await?;
    let emails: Vec<String> = matching(&trip, &query, &filter)
        .order_by(SkiTripSignup::email)
        .get()
        .await?
        .into_iter()
        .map(|signup| signup.email)
        .collect();
    let signups = matching(&trip, &query, &filter);
    let signups = match query.sort(&["name", "created_at"]) {
        Some(("name", desc)) => signups.order_by(if desc {
            SkiTripSignup::name.desc()
        } else {
            SkiTripSignup::name.asc()
        }),
        Some((_, false)) => signups.order_by(SkiTripSignup::created_at.asc()),
        _ => signups.order_by(SkiTripSignup::created_at.desc()),
    };
    let signups = signups
        .order_by(SkiTripSignup::id.desc())
        .paginate(query.per_page())
        .await?
        .with_query_string()
        .map(|signup| SignupRow {
            id: signup.id,
            dates: signup.dates().into_iter().map(TripDate::label).collect(),
            name: signup.name,
            email: signup.email,
            phone: signup.phone,
            discord_handle: signup.discord_handle,
            community: signup.community.map(Community::label),
            tier: signup.tier.label(),
            lesson_slot: signup.lesson_slot.map(LessonSlot::label),
            carpool_role: signup.carpool_role,
            carpool_seats: signup.carpool_seats,
            carries_gear: signup.carries_gear,
            departure_area: signup.departure_area,
            notes: signup.notes,
            created_at: table::date_time(signup.created_at),
        });

    Ok(inertia::render(
        "admin/ski-trip/Show",
        props! {
            signups,
            emails,
            headcount => trip.headcount().await?,
            trip => TripFields {
                path: SkiTrip::PATH,
                status: trip.status,
                planned_date: trip.planned_date().label(),
                banner_message: trip.banner_message,
            },
            statuses => SkiTripStatus::ALL.map(|status| StatusOption {
                value: status,
                label: status.label(),
                message: status.message(),
            }),
            dates => choices(&TripDate::ALL, TripDate::label),
            tiers => choices(&ParticipationTier::ALL, ParticipationTier::label),
            filter,
            table => query,
        },
    ))
}

/// The sign-ups the page's search and filters leave, which the table, the emails, and the CSV share.
fn matching(trip: &SkiTrip, query: &TableQuery, filter: &SignupFilter) -> Builder<SkiTripSignup> {
    let mut signups = SkiTripSignup::query().filter(SkiTripSignup::ski_trip_id.eq(trip.id));
    if let Some(search) = query.search() {
        signups = signups.filter(SkiTripSignup::name.contains(search) | SkiTripSignup::email.contains(search));
    }
    if let Some(date) = filter.date {
        signups = signups.filter(date.is_attended());
    }
    if let Some(tier) = filter.tier {
        signups = signups.filter(SkiTripSignup::tier.eq(tier));
    }
    if let Some(role) = filter.carpool_role {
        signups = signups.filter(SkiTripSignup::carpool_role.eq(role));
    }
    signups
}

#[laravel::input]
#[validate(authorize(AdminPolicy::access_panel))]
pub struct TripForm {
    status: SkiTripStatus,
    #[validate(max_length(500), label = "banner message")]
    banner_message: Option<String>,
}

pub async fn update(Valid(form): Valid<TripForm>) -> laravel::Result<Redirect> {
    let mut trip = SkiTrip::current().await?;
    update!(trip {
        status: form.status,
        banner_message: form.banner_message,
    })
    .await?;

    inertia::flash("toast", "Saved")?;
    Ok(Redirect::back())
}

/// The table's "Delete selected" bulk action, for spam and for people who can't come anymore.
pub mod signups {
    use super::*;

    pub async fn destroy(Valid(selection): Valid<Selection>) -> laravel::Result<Redirect> {
        SkiTripSignup::destroy(selection.ids).await?;

        inertia::flash("toast", "Deleted")?;
        Ok(Redirect::back())
    }
}

/// The CSV of the filtered sign-ups, for matching carpools in a spreadsheet.
pub mod exports {
    use super::*;

    const HEADINGS: [&str; 15] = [
        "Name",
        "Email",
        "Phone",
        "Discord",
        "Community",
        "Jan 30",
        "Feb 6",
        "Tier",
        "Lesson slot",
        "Carpool role",
        "Open seats",
        "Carries gear",
        "Departure area",
        "Notes",
        "Signed up",
    ];

    pub async fn show(
        Query(query): Query<TableQuery>,
        Query(filter): Query<SignupFilter>,
    ) -> laravel::Result<Download> {
        let trip = SkiTrip::current().await?;
        let signups = matching(&trip, &query, &filter)
            .order_by(SkiTripSignup::carpool_role)
            .order_by(SkiTripSignup::departure_area)
            .order_by(SkiTripSignup::id)
            .get()
            .await?;

        // Excel reads a CSV without a byte order mark as Windows-1252, which garbles accented names...
        let mut csv = String::from("\u{feff}");
        csv.push_str(&line(HEADINGS.map(str::to_owned)));
        for signup in signups {
            csv.push_str(&line([
                signup.name,
                signup.email,
                signup.phone.unwrap_or_default(),
                signup.discord_handle.unwrap_or_default(),
                signup.community.map(Community::label).unwrap_or_default().to_owned(),
                yes_no(signup.attends_primary),
                yes_no(signup.attends_backup),
                signup.tier.label().to_owned(),
                signup.lesson_slot.map(LessonSlot::label).unwrap_or_default().to_owned(),
                role(signup.carpool_role).to_owned(),
                signup.carpool_seats.map(|seats| seats.to_string()).unwrap_or_default(),
                yes_no(signup.carries_gear),
                signup.departure_area.unwrap_or_default(),
                signup.notes.unwrap_or_default(),
                table::date_time(signup.created_at),
            ]));
        }

        Ok(Download::new("ski-trip-signups.csv", csv))
    }

    fn yes_no(value: bool) -> String {
        if value { "yes" } else { "no" }.to_owned()
    }

    fn role(role: CarpoolRole) -> &'static str {
        match role {
            CarpoolRole::Driver => "driver",
            CarpoolRole::Rider => "rider",
            CarpoolRole::Solo => "solo",
        }
    }

    fn line(values: [String; HEADINGS.len()]) -> String {
        format!("{}\r\n", values.map(|value| cell(&value)).join(","))
    }

    /// A quoted cell. Anyone can fill in the public form, so a value a spreadsheet would run as a
    /// formula gets a leading apostrophe, which makes it text.
    fn cell(value: &str) -> String {
        let guard = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
            "'"
        } else {
            ""
        };

        format!("\"{guard}{}\"", value.replace('"', "\"\""))
    }
}
