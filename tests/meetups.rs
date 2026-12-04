//! Which meetups are published, upcoming, in progress, and past: the PHP app's MeetupScopeTest
//! and TimezoneTest.

use app::models::{LocalDateTime, Meetup, MeetupStatus};
use laravel::model::create;
use laravel::testing::prelude::*;

fn hours_from_now(hours: i64) -> LocalDateTime {
    laravel::now().checked_add(hours.hours()).unwrap().into()
}

async fn meetup(starts_in: i64, ends_in: Option<i64>) -> laravel::Result<Meetup> {
    create!(Meetup::factory() {
        starts_at: hours_from_now(starts_in),
        ends_at: ends_in.map(hours_from_now),
    })
    .await
}

async fn count(condition: laravel::db::Condition) -> laravel::Result<u64> {
    Meetup::query().filter(condition).count().await
}

#[laravel::test]
async fn only_published_meetups_are_published(_app: Application) -> laravel::Result<()> {
    Meetup::factory().create().await?;
    Meetup::factory().draft().create().await?;
    Meetup::factory().cancelled().create().await?;

    assert_eq!(count(Meetup::is_published()).await?, 1);

    Ok(())
}

#[laravel::test]
async fn upcoming_and_past_split_meetups_at_their_end(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let future = meetup(24, Some(26)).await?;
    let in_progress = meetup(-1, Some(1)).await?;
    let just_ended = meetup(-4, Some(-2)).await?;
    let yesterday = meetup(-24, Some(-21)).await?;
    let open_ended_recent = meetup(-2, None).await?;
    let open_ended_old = meetup(-4, None).await?;

    let ids = async |condition| -> laravel::Result<Vec<u64>> {
        let mut ids: Vec<_> = Meetup::query()
            .filter(condition)
            .get()
            .await?
            .iter()
            .map(|m| m.id)
            .collect();
        ids.sort();
        Ok(ids)
    };
    assert_eq!(
        ids(Meetup::is_upcoming()).await?,
        [future.id, in_progress.id, open_ended_recent.id],
        "a meetup without an end time stays upcoming for three hours"
    );
    assert_eq!(
        ids(Meetup::is_past()).await?,
        [just_ended.id, yesterday.id, open_ended_old.id]
    );
    assert!(in_progress.is_in_progress() && !in_progress.has_ended());
    assert!(open_ended_recent.is_in_progress());
    assert!(open_ended_old.has_ended() && !open_ended_old.is_in_progress());
    assert!(!future.is_in_progress() && !future.has_ended());

    Ok(())
}

#[laravel::test]
async fn the_scopes_chain(_app: Application) -> laravel::Result<()> {
    meetup(24, None).await?;
    meetup(-24, Some(-21)).await?;
    Meetup::factory().draft().create().starts_at(hours_from_now(24)).await?;

    assert_eq!(count(Meetup::is_published() & Meetup::is_upcoming()).await?, 1);
    assert_eq!(count(Meetup::is_upcoming()).await?, 2);

    Ok(())
}

/// An organizer types 7pm as New York time; the meetup runs 7pm to 10pm there, not in UTC.
#[laravel::test]
async fn an_evening_meetup_runs_in_capital_region_time(app: Application) -> laravel::Result<()> {
    let meetup = create!(Meetup::factory() {
        status: MeetupStatus::Published,
        starts_at: LocalDateTime("2026-09-04T19:00:00".parse()?),
        ends_at: Some(LocalDateTime("2026-09-04T22:00:00".parse()?)),
    })
    .await?;
    let only_this = |condition| Meetup::is_published() & condition & Meetup::id.eq(meetup.id);

    // 8:30pm in New York.
    app.travel_to("2026-09-05T00:30:00Z".parse::<laravel::time::Timestamp>()?);
    assert!(meetup.is_in_progress());
    assert_eq!(count(only_this(Meetup::is_upcoming())).await?, 1);

    // 9am the next morning.
    app.travel_to("2026-09-05T13:00:00Z".parse::<laravel::time::Timestamp>()?);
    assert!(meetup.has_ended());
    assert_eq!(count(only_this(Meetup::is_past())).await?, 1);

    Ok(())
}
