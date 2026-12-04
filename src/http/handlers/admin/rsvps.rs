//! Filament's `RsvpResource`: the list, with a create modal and deletes.

use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde::Serialize;

use super::table::{self, Selection, TableQuery};
use crate::models::{AdminPolicy, Meetup, Rsvp};

#[derive(Serialize)]
struct RsvpRow {
    id: u64,
    meetup: String,
    name: String,
    email: String,
    created_at: String,
}

#[derive(Serialize)]
struct MeetupOption {
    id: u64,
    title: String,
}

pub async fn index(Query(query): Query<TableQuery>) -> laravel::Result<Page> {
    let mut rsvps = Rsvp::query()
        .with(Rsvp::meetup)
        .join("meetups", Meetup::id.eq(Rsvp::meetup_id));
    if let Some(search) = query.search() {
        rsvps =
            rsvps.filter(Meetup::title.contains(search) | Rsvp::name.contains(search) | Rsvp::email.contains(search));
    }
    rsvps = match query.sort(&["meetup", "name", "created_at"]) {
        Some(("meetup", desc)) => rsvps.order_by(if desc {
            Meetup::title.desc()
        } else {
            Meetup::title.asc()
        }),
        Some(("name", desc)) => rsvps.order_by(if desc { Rsvp::name.desc() } else { Rsvp::name.asc() }),
        Some((_, desc)) => rsvps.order_by(if desc {
            Rsvp::created_at.desc()
        } else {
            Rsvp::created_at.asc()
        }),
        None => rsvps,
    };
    let rsvps = rsvps
        .order_by(Rsvp::id)
        .paginate(query.per_page())
        .await?
        .with_query_string()
        .map(|rsvp| RsvpRow {
            id: rsvp.id,
            meetup: rsvp.meetup.title.clone(),
            name: rsvp.name,
            email: rsvp.email,
            created_at: table::date_time(rsvp.created_at),
        });
    let meetups: Vec<MeetupOption> = Meetup::query()
        .order_by(Meetup::title)
        .get()
        .await?
        .into_iter()
        .map(|meetup| MeetupOption {
            id: meetup.id,
            title: meetup.title,
        })
        .collect();

    Ok(inertia::render(
        "admin/rsvps/Index",
        props! { rsvps, meetups, table => query },
    ))
}

#[laravel::input(fills = Rsvp)]
pub struct RsvpForm {
    #[validate(required, exists(Meetup::id), label = "meetup")]
    meetup_id: u64,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, email, max_length(255), label = "email address")]
    email: String,
}

impl ValidatesRequest for RsvpForm {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.can(AdminPolicy::access_panel, ()).await
    }

    /// `rsvps` is unique on (`meetup_id`, `email`), so say so instead of failing the insert.
    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let unique = Rule::unique(Rsvp::email)
            .filter(Rsvp::meetup_id.eq(self.meetup_id))
            .message("This email has already RSVPed to that meetup.");
        Ok(rules.field("email", [unique]))
    }
}

pub async fn store(Valid(form): Valid<RsvpForm>) -> laravel::Result<Redirect> {
    create!(Rsvp { ..form }).await?;

    inertia::flash("toast", "Created")?;
    Ok(redirect!(index))
}

pub async fn destroy(rsvp: Rsvp) -> laravel::Result<Redirect> {
    rsvp.delete().await?;

    inertia::flash("toast", "Deleted")?;
    Ok(Redirect::back())
}

/// The table's "Delete selected" bulk action, on this page and in the meetup's RSVPs.
pub mod selected {
    use super::*;

    pub async fn destroy(Valid(selection): Valid<Selection>) -> laravel::Result<Redirect> {
        Rsvp::destroy(selection.ids).await?;

        inertia::flash("toast", "Deleted")?;
        Ok(Redirect::back())
    }
}
