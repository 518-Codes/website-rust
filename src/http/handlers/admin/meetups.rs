//! Filament's `MeetupResource`: the list, create, and edit pages, with the RSVPs relation manager
//! on the edit page.

pub mod duplicates;
pub mod geocodes;

use std::collections::HashMap;

use laravel::db;
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde::Serialize;

use super::table::{self, TableQuery};
use crate::models::{AdminPolicy, Image, LocalDateTime, Meetup, MeetupScheduleItem, MeetupStatus, Rsvp, Tag};
use crate::services::geocoding;

#[derive(Serialize)]
struct MeetupRow {
    id: u64,
    title: String,
    location: String,
    starts_at: String,
    status: MeetupStatus,
    rsvps_count: u64,
}

pub async fn index(Query(query): Query<TableQuery>) -> laravel::Result<Page> {
    let mut meetups = Meetup::query().with_count(Meetup::rsvps);
    if let Some(search) = query.search() {
        meetups = meetups.filter(Meetup::title.contains(search) | Meetup::location.contains(search));
    }
    meetups = match query.sort(&["title", "starts_at", "rsvps_count"]) {
        Some(("title", desc)) => meetups.order_by(if desc {
            Meetup::title.desc()
        } else {
            Meetup::title.asc()
        }),
        Some(("starts_at", desc)) => meetups.order_by(if desc {
            Meetup::starts_at.desc()
        } else {
            Meetup::starts_at.asc()
        }),
        Some((_, desc)) => {
            let count = db::raw!("(select count(*) from rsvps where rsvps.meetup_id = meetups.id)");
            meetups.order_by(if desc { count.desc() } else { count.asc() })
        }
        None => meetups,
    };
    let meetups = meetups
        .order_by(Meetup::id)
        .paginate(query.per_page())
        .await?
        .with_query_string()
        .map(|meetup| MeetupRow {
            id: meetup.id,
            rsvps_count: meetup.rsvps.count(),
            title: meetup.title,
            location: meetup.location,
            starts_at: table::date_time(meetup.starts_at),
            status: meetup.status,
        });

    Ok(inertia::render(
        "admin/meetups/Index",
        props! { meetups, table => query },
    ))
}

pub async fn create() -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/meetups/Create",
        props! { tags => tag_options().await? },
    ))
}

pub async fn store(Valid(form): Valid<MeetupForm>) -> laravel::Result<Redirect> {
    let form = form.geocoded().await;
    let images = store_uploads(&form.images).await?;

    let meetup = db::transaction(async |_| {
        let meetup = create!(Meetup {
            title: &form.title,
            slug: &form.slug,
            description: &form.description,
            what_to_expect: form.what_to_expect.clone(),
            location: &form.location,
            latitude: form.latitude.clone(),
            longitude: form.longitude.clone(),
            starts_at: LocalDateTime(form.starts_at),
            ends_at: form.ends_at.map(LocalDateTime),
            status: form.status,
            contact_email: form.contact_email.clone(),
        })
        .await?;
        save_relations(&meetup, &form, images).await?;

        Ok(meetup)
    })
    .await?;

    inertia::flash("toast", "Created")?;
    if form.another {
        return Ok(redirect!(create));
    }
    Ok(redirect!(edit, &meetup))
}

#[derive(Serialize)]
struct MeetupFields {
    id: u64,
    title: String,
    slug: String,
    description: String,
    what_to_expect: Option<String>,
    location: String,
    latitude: Option<Decimal>,
    longitude: Option<Decimal>,
    starts_at: String,
    ends_at: Option<String>,
    status: MeetupStatus,
    contact_email: Option<String>,
    tags: Vec<u64>,
    schedule_items: Vec<ScheduleItemFields>,
    images: Vec<ImageFields>,
}

#[derive(Serialize)]
struct ScheduleItemFields {
    id: u64,
    time: String,
    title: String,
    note: Option<String>,
}

#[derive(Serialize)]
struct ImageFields {
    id: u64,
    path: String,
    url: Option<String>,
    alt: Option<String>,
}

#[derive(Serialize)]
struct RsvpRow {
    id: u64,
    name: String,
    email: String,
    created_at: String,
}

/// The RSVPs relation manager's table state, kept apart from any other table on the page.
#[laravel::query]
#[derive(Serialize)]
pub struct RsvpTableQuery {
    #[default]
    #[validate(max_length(255))]
    pub rsvps_search: String,
    pub rsvps_sort: Option<String>,
    #[default = 10]
    pub rsvps_per_page: u64,
}

pub async fn edit(mut meetup: Meetup, Query(query): Query<RsvpTableQuery>) -> laravel::Result<Page> {
    meetup
        .load((
            Meetup::tags,
            Meetup::schedule_items.query(|items| {
                items
                    .order_by(MeetupScheduleItem::order)
                    .order_by(MeetupScheduleItem::id)
            }),
            Meetup::images.query(|images| images.order_by(Image::order).order_by(Image::id)),
        ))
        .await?;

    let mut images = Vec::with_capacity(meetup.images.len());
    for image in meetup.images.iter() {
        images.push(ImageFields {
            id: image.id,
            url: image.url().await.ok(),
            path: image.path.clone(),
            alt: image.alt.clone(),
        });
    }
    let rsvps = rsvps(&meetup, &query).await?;
    let fields = MeetupFields {
        id: meetup.id,
        tags: meetup.tags.iter().map(|tag| tag.id).collect(),
        schedule_items: meetup
            .schedule_items
            .iter()
            .map(|item| ScheduleItemFields {
                id: item.id,
                time: item.time.clone(),
                title: item.title.clone(),
                note: item.note.clone(),
            })
            .collect(),
        images,
        starts_at: table::input_date_time(meetup.starts_at),
        ends_at: meetup.ends_at.map(table::input_date_time),
        title: meetup.title,
        slug: meetup.slug,
        description: meetup.description,
        what_to_expect: meetup.what_to_expect,
        location: meetup.location,
        latitude: meetup.latitude,
        longitude: meetup.longitude,
        status: meetup.status,
        contact_email: meetup.contact_email,
    };
    let table = TableQuery {
        search: query.rsvps_search,
        sort: query.rsvps_sort,
        per_page: query.rsvps_per_page,
    };

    Ok(inertia::render(
        "admin/meetups/Edit",
        props! { meetup => fields, tags => tag_options().await?, rsvps, rsvps_table => table },
    ))
}

pub async fn update(mut meetup: Meetup, Valid(form): Valid<MeetupForm>) -> laravel::Result<Redirect> {
    let form = form.geocoded().await;
    let images = store_uploads(&form.images).await?;

    db::transaction(async |_| {
        update!(meetup {
            title: &form.title,
            slug: &form.slug,
            description: &form.description,
            what_to_expect: form.what_to_expect.clone(),
            location: &form.location,
            latitude: form.latitude.clone(),
            longitude: form.longitude.clone(),
            starts_at: LocalDateTime(form.starts_at),
            ends_at: form.ends_at.map(LocalDateTime),
            status: form.status,
            contact_email: form.contact_email.clone(),
        })
        .await?;
        save_relations(&meetup, &form, images).await
    })
    .await?;

    inertia::flash("toast", "Saved")?;
    Ok(redirect!(edit, &meetup))
}

pub async fn destroy(meetup: Meetup) -> laravel::Result<Redirect> {
    delete(meetup).await?;

    inertia::flash("toast", "Deleted")?;
    Ok(redirect!(index))
}

/// Deletes a meetup with its gallery rows. The database cascades its tags, RSVPs, and schedule;
/// the image files stay, since a duplicated meetup shares them.
pub async fn delete(meetup: Meetup) -> laravel::Result<()> {
    db::transaction(async |_| {
        let images = meetup.images().get().await?;
        for image in images {
            image.delete().await?;
        }
        meetup.delete().await
    })
    .await
}

/// The create and edit form. Times are New York wall-clock times, as the form shows them.
#[laravel::input]
pub struct MeetupForm {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(required, max_length(255))]
    slug: String,
    #[validate(required)]
    description: String,
    what_to_expect: Option<String>,
    #[validate(required, max_length(255))]
    location: String,
    #[validate(between(-90.0, 90.0))]
    latitude: Option<Decimal>,
    #[validate(between(-180.0, 180.0))]
    longitude: Option<Decimal>,
    #[validate(required, label = "starts at")]
    starts_at: civil::DateTime,
    #[validate(label = "ends at")]
    ends_at: Option<civil::DateTime>,
    status: MeetupStatus,
    #[validate(email, max_length(255), label = "organiser email")]
    contact_email: Option<String>,
    #[serde(default)]
    #[validate(bail, max_items(50), each(exists(Tag::id)))]
    tags: Vec<u64>,
    #[serde(default)]
    #[validate(max_items(50))]
    schedule_items: Vec<ScheduleItemForm>,
    #[serde(default)]
    #[validate(max_items(20))]
    images: Vec<ImageForm>,
    /// "Create & create another".
    #[serde(default)]
    another: bool,
}

#[laravel::input]
pub struct ScheduleItemForm {
    id: Option<u64>,
    #[validate(required, max_length(10))]
    time: String,
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(255))]
    note: Option<String>,
}

/// One gallery image: an existing one (`id`), a new upload (`file`), or an existing one with a
/// replacement file.
#[laravel::input]
pub struct ImageForm {
    id: Option<u64>,
    #[validate(
        required_without(id).message("The :attribute field is required."),
        image,
        max_kilobytes(12288),
        label = "path"
    )]
    file: Option<UploadedFile>,
    #[validate(max_length(255), label = "alt text")]
    alt: Option<String>,
}

impl ValidatesRequest for MeetupForm {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.can(AdminPolicy::access_panel, ()).await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let mut unique = Rule::unique(Meetup::slug);
        if request.route("meetup").is_some() {
            let meetup: Meetup = request.model("meetup").await?;
            unique = unique.ignore(meetup.id);
        }

        Ok(rules.field("slug", [unique]))
    }
}

impl MeetupForm {
    /// Fills blank coordinates from the location, as the PHP pages' `mutateFormDataBefore*` did.
    /// PHP's `empty()` counts `0` as blank too.
    async fn geocoded(mut self) -> Self {
        let blank = |value: &Option<Decimal>| value.as_ref().is_none_or(Decimal::is_zero);
        if blank(&self.latitude)
            && blank(&self.longitude)
            && let Some(coordinates) = geocoding::geocode(&self.location).await
        {
            self.latitude = Some(coordinates.lat);
            self.longitude = Some(coordinates.lng);
        }
        self.latitude = self.latitude.map(|value| value.round(7));
        self.longitude = self.longitude.map(|value| value.round(7));
        self
    }
}

/// Stores each new upload on the default disk under `meetup-images/`, where Filament's
/// `FileUpload` put them, so the PHP app serves them from the same disk. Keyed by form position.
async fn store_uploads(images: &[ImageForm]) -> laravel::Result<HashMap<usize, String>> {
    let mut paths = HashMap::new();
    for (position, image) in images.iter().enumerate() {
        if let Some(file) = &image.file {
            paths.insert(position, file.store("meetup-images").await?);
        }
    }
    Ok(paths)
}

/// Saves the tags, schedule, and gallery as Filament's relationship fields did: rows the form
/// dropped are deleted, the rest are updated or created, and `order` follows the form, from 1.
async fn save_relations(
    meetup: &Meetup,
    form: &MeetupForm,
    mut uploads: HashMap<usize, String>,
) -> laravel::Result<()> {
    meetup.tags().sync(&form.tags).await?;

    let mut items: HashMap<u64, MeetupScheduleItem> = meetup
        .schedule_items()
        .get()
        .await?
        .into_iter()
        .map(|item| (item.id, item))
        .collect();
    let kept: Vec<u64> = form.schedule_items.iter().filter_map(|item| item.id).collect();
    for id in items
        .keys()
        .copied()
        .filter(|id| !kept.contains(id))
        .collect::<Vec<_>>()
    {
        if let Some(item) = items.remove(&id) {
            item.delete().await?;
        }
    }
    for (position, input) in form.schedule_items.iter().enumerate() {
        let order = u16::try_from(position + 1).unwrap_or(u16::MAX);
        match input.id.and_then(|id| items.remove(&id)) {
            Some(mut item) => {
                update!(item {
                    time: &input.time,
                    title: &input.title,
                    note: input.note.clone(),
                    order,
                })
                .await?;
            }
            None => {
                create!(MeetupScheduleItem {
                    meetup_id: meetup.id,
                    time: &input.time,
                    title: &input.title,
                    note: input.note.clone(),
                    order,
                })
                .await?;
            }
        }
    }

    let mut images: HashMap<u64, Image> = meetup
        .images()
        .get()
        .await?
        .into_iter()
        .map(|image| (image.id, image))
        .collect();
    let kept: Vec<u64> = form.images.iter().filter_map(|image| image.id).collect();
    for id in images
        .keys()
        .copied()
        .filter(|id| !kept.contains(id))
        .collect::<Vec<_>>()
    {
        if let Some(image) = images.remove(&id) {
            image.delete().await?;
        }
    }
    // The gallery counts from 0, as the PHP app's seeded and uploaded images do (its repeater has
    // no order column, so new rows took the column default).
    for (position, input) in form.images.iter().enumerate() {
        let order = u32::try_from(position).unwrap_or(u32::MAX);
        let upload = uploads.remove(&position);
        match input.id.and_then(|id| images.remove(&id)) {
            Some(mut image) => {
                let path = upload.unwrap_or_else(|| image.path.clone());
                update!(image {
                    path,
                    alt: input.alt.clone(),
                    order
                })
                .await?;
            }
            None => {
                let Some(path) = upload else { continue };
                create!(meetup.images() { path, alt: input.alt.clone(), order }).await?;
            }
        }
    }

    Ok(())
}

async fn rsvps(meetup: &Meetup, query: &RsvpTableQuery) -> laravel::Result<laravel::pagination::Paginator<RsvpRow>> {
    let table = TableQuery {
        search: query.rsvps_search.clone(),
        sort: query.rsvps_sort.clone(),
        per_page: query.rsvps_per_page,
    };
    let mut rsvps = Rsvp::query().filter(Rsvp::meetup_id.eq(meetup.id));
    if let Some(search) = table.search() {
        rsvps = rsvps.filter(Rsvp::name.contains(search) | Rsvp::email.contains(search));
    }
    rsvps = match table.sort(&["name", "created_at"]) {
        Some(("name", desc)) => rsvps.order_by(if desc { Rsvp::name.desc() } else { Rsvp::name.asc() }),
        Some((_, desc)) => rsvps.order_by(if desc {
            Rsvp::created_at.desc()
        } else {
            Rsvp::created_at.asc()
        }),
        None => rsvps,
    };

    Ok(rsvps
        .order_by(Rsvp::id)
        .paginate(table.per_page())
        .page_name("rsvps_page")
        .await?
        .with_query_string()
        .map(|rsvp| RsvpRow {
            id: rsvp.id,
            name: rsvp.name,
            email: rsvp.email,
            created_at: table::date_time(rsvp.created_at),
        }))
}

#[derive(Serialize)]
struct TagOption {
    id: u64,
    name: String,
}

async fn tag_options() -> laravel::Result<Vec<TagOption>> {
    Ok(Tag::query()
        .order_by(Tag::name)
        .get()
        .await?
        .into_iter()
        .map(|tag| TagOption {
            id: tag.id,
            name: tag.name,
        })
        .collect())
}

/// The table's "Delete selected" bulk action.
pub mod selected {
    use super::*;
    use crate::http::handlers::admin::table::Selection;

    pub async fn destroy(Valid(selection): Valid<Selection>) -> laravel::Result<Redirect> {
        for meetup in Meetup::query().filter(Meetup::id.is_in(selection.ids)).get().await? {
            delete(meetup).await?;
        }

        inertia::flash("toast", "Deleted")?;
        Ok(Redirect::back())
    }
}
