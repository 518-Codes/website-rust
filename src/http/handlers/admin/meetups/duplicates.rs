//! The meetups table's "Duplicate to next week" action (Filament's `ReplicateAction`).

use laravel::db;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::ToSpan;

use crate::models::{LocalDateTime, Meetup, MeetupStatus};

pub async fn store(meetup: Meetup) -> laravel::Result<Redirect> {
    let copy = duplicate(&meetup).await?;

    inertia::flash("toast", "Draft created for next week")?;
    Ok(redirect!(super::edit, &copy))
}

/// A draft copy one week later, at the same New York wall-clock time across a daylight saving
/// change, with the same tags, schedule, and images and none of the RSVPs. Its slug is the
/// title and new date, with `-2`, `-3`, … when that's taken.
pub async fn duplicate(meetup: &Meetup) -> laravel::Result<Meetup> {
    let starts_at = next_week(meetup.starts_at);
    let base = format!("{}-{}", meetup.title.slug(), starts_at.0.strftime("%Y-%m-%d"));
    let mut slug = base.clone();
    for suffix in 2.. {
        if !Meetup::query().filter(Meetup::slug.eq(&slug)).exists().await? {
            break;
        }
        slug = format!("{base}-{suffix}");
    }

    db::transaction(async |_| {
        let copy = create!(Meetup {
            slug: &slug,
            starts_at,
            ends_at: meetup.ends_at.map(next_week),
            status: MeetupStatus::Draft,
            ..meetup.replicate()
        })
        .await?;

        let tags: Vec<u64> = meetup.tags().get().await?.iter().map(|tag| tag.id).collect();
        copy.tags().sync(&tags).await?;
        for item in meetup.schedule_items().get().await? {
            create!(copy.schedule_items() {
                time: item.time,
                title: item.title,
                note: item.note,
                order: item.order,
            })
            .await?;
        }
        for image in meetup.images().get().await? {
            create!(copy.images() {
                path: image.path,
                alt: image.alt,
                order: image.order,
            })
            .await?;
        }

        Ok(copy)
    })
    .await
}

fn next_week(time: LocalDateTime) -> LocalDateTime {
    LocalDateTime(time.0.checked_add(7.days()).expect("a week later is in range"))
}
