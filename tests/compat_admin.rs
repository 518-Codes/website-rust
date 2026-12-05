//! The admin panel's writes on a database the PHP app created. An admin from the PHP fixture
//! creates, edits, duplicates, and deletes a meetup through the panel, and the rows land in the
//! formats the PHP app writes. scripts/compat/test.sh runs this after tests/compat.rs, on the same
//! restored fixture, because these writes commit and tests/compat.rs counts rows. Without
//! `COMPAT_DATABASE_URL` it skips, unless `COMPAT_REQUIRED=1`.

use app::models::User;
use laravel::db;
use laravel::db::AnyRow as Row;
use laravel::http::client::{self, Attachment};
use laravel::storage;
use laravel::testing::prelude::*;

const ADMIN: (&str, &str) = ("admin@518.codes", "admin-password");
const MEMBER: (&str, &str) = ("grace@518.codes", "member-password");

fn compat_app() -> Application {
    app::testing::compat().create()
}

fn has_fixture() -> bool {
    if std::env::var("COMPAT_DATABASE_URL").is_ok_and(|url| !url.is_empty()) {
        return true;
    }
    assert!(
        std::env::var_os("COMPAT_REQUIRED").is_none(),
        "COMPAT_REQUIRED is set but COMPAT_DATABASE_URL isn't; run scripts/compat/test.sh"
    );
    eprintln!("skipped: run scripts/compat/test.sh to test against the PHP app's database");
    false
}

fn is_postgres() -> bool {
    !std::env::var("COMPAT_DATABASE_URL").unwrap().starts_with("sqlite:")
}

async fn admin() -> laravel::Result<User> {
    User::first_where(User::email.eq(ADMIN.0))
        .await?
        .ok_or_else(|| laravel::abort(404))
}

fn text(row: &Row, column: &str) -> String {
    row.try_get::<Option<String>>(column)
        .unwrap()
        .unwrap_or_else(|| "NULL".into())
}

async fn meetup_row(slug: &str) -> laravel::Result<Row> {
    let rows = db::query!(
        "SELECT CAST(id AS TEXT) AS id, title, status, description, CAST(what_to_expect AS TEXT) AS what_to_expect,
            CAST(starts_at AS TEXT) AS starts_at, CAST(ends_at AS TEXT) AS ends_at,
            CAST(latitude AS TEXT) AS latitude, CAST(longitude AS TEXT) AS longitude,
            CAST(contact_email AS TEXT) AS contact_email, CAST(created_at AS TEXT) AS created_at
        FROM meetups WHERE slug = {slug}"
    )
    .select()
    .await?;
    Ok(rows.into_iter().next().unwrap_or_else(|| panic!("no meetup `{slug}`")))
}

/// `meetup_tag` tag ids, schedule items as `time|title|note|order`, and images as
/// `type|path|alt|order`, each in order.
async fn relations(id: &str) -> laravel::Result<(Vec<String>, Vec<String>, Vec<String>)> {
    let id: i64 = id.parse()?;
    let tags =
        db::query!("SELECT CAST(tag_id AS TEXT) AS tag_id FROM meetup_tag WHERE meetup_id = {id} ORDER BY tag_id")
            .select()
            .await?
            .iter()
            .map(|row| text(row, "tag_id"))
            .collect();
    let items = db::query!(
        "SELECT time, title, CAST(note AS TEXT) AS note, CAST(\"order\" AS TEXT) AS position
        FROM meetup_schedule_items WHERE meetup_id = {id} ORDER BY \"order\", id"
    )
    .select()
    .await?
    .iter()
    .map(|row| {
        ["time", "title", "note", "position"]
            .map(|column| text(row, column))
            .join("|")
    })
    .collect();
    let images = db::query!(
        "SELECT imageable_type, path, CAST(alt AS TEXT) AS alt, CAST(\"order\" AS TEXT) AS position
        FROM images WHERE imageable_id = {id} AND imageable_type = 'App\\Models\\Meetup' ORDER BY \"order\", id"
    )
    .select()
    .await?
    .iter()
    .map(|row| {
        ["imageable_type", "path", "alt", "position"]
            .map(|column| text(row, column))
            .join("|")
    })
    .collect();
    Ok((tags, items, images))
}

fn pairs(fields: &[(&str, &str)]) -> Vec<(String, String)> {
    fields
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

#[laravel::test(app = compat_app)]
async fn admins_log_in_to_the_panel_with_their_php_password_hashes(app: Application) {
    if !has_fixture() {
        return;
    }
    app.post("/admin/login")
        .form([("email", MEMBER.0), ("password", MEMBER.1)])
        .await
        .assert_invalid(&["email"])
        .assert_guest();
    app.post("/admin/login")
        .form([("email", ADMIN.0), ("password", ADMIN.1)])
        .await
        .assert_redirect_to("/admin")
        .assert_authenticated();
}

#[laravel::test(app = compat_app)]
async fn an_admin_creates_edits_duplicates_and_deletes_a_meetup(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let _disk = storage::fake("local")?;
    let http = client::fake().with("nominatim.openstreetmap.org/*", json!([]));
    let admin = admin().await?;
    let pg = is_postgres();

    // Create, with a tag, two schedule items, and an uploaded image. Times are New York wall-clock.
    let description = "<p>Hands-on &quot;Rust&quot; night &amp; demos.</p>";
    app.post("/admin/meetups")
        .acting_as(&admin)
        .attach("images[0][file]", Attachment::fake_image("photo.png", 64, 48))
        .form(pairs(&[
            ("title", "Compat Night"),
            ("slug", "compat-night"),
            ("description", description),
            ("location", "Albany, NY"),
            ("latitude", "42.6525793"),
            ("longitude", "-73.7562317"),
            ("starts_at", "2027-03-11T18:00"),
            ("ends_at", "2027-03-11T21:30"),
            ("status", "draft"),
            ("contact_email", "host@example.com"),
            ("tags[0]", "5"),
            ("tags[1]", "3"),
            ("schedule_items[0][time]", "6:00 PM"),
            ("schedule_items[0][title]", "Doors"),
            ("schedule_items[1][time]", "7:00 PM"),
            ("schedule_items[1][title]", "Talks"),
            ("schedule_items[1][note]", "Two lightning talks"),
            ("images[0][alt]", "The room"),
        ]))
        .await
        .assert_redirect();
    http.assert_nothing_sent();

    let row = meetup_row("compat-night").await?;
    let id = text(&row, "id");
    assert_eq!(text(&row, "status"), "draft");
    assert_eq!(text(&row, "description"), description);
    assert_eq!(text(&row, "what_to_expect"), "NULL");
    assert_eq!(
        text(&row, "starts_at"),
        "2027-03-11 18:00:00",
        "PHP reads a naive New York time"
    );
    assert_eq!(text(&row, "ends_at"), "2027-03-11 21:30:00");
    assert_eq!(text(&row, "contact_email"), "host@example.com");
    if pg {
        assert_eq!(
            (text(&row, "latitude"), text(&row, "longitude")),
            ("42.6525793".into(), "-73.7562317".into())
        );
        let created = text(&row, "created_at");
        assert_eq!(created.len(), 19, "timestamp(0) without time zone: {created}");
    }
    let (tags, items, images) = relations(&id).await?;
    assert_eq!(tags, ["3", "5"]);
    assert_eq!(items, ["6:00 PM|Doors|NULL|1", "7:00 PM|Talks|Two lightning talks|2"]);
    assert_eq!(images.len(), 1);
    let image = images[0].split('|').collect::<Vec<_>>();
    assert_eq!(
        image[0], "App\\Models\\Meetup",
        "the morph type PHP's Image model expects"
    );
    assert!(
        image[1].starts_with("meetup-images/") && image[1].ends_with(".png"),
        "{}",
        image[1]
    );
    assert_eq!(&image[2..], ["The room", "0"]);
    let path = image[1].to_owned();

    // Edit: publish it, swap a tag, reorder and trim the schedule, and keep the image.
    let meetup_id: i64 = id.parse()?;
    let item_ids: Vec<String> = db::query!(
        "SELECT CAST(id AS TEXT) AS id FROM meetup_schedule_items WHERE meetup_id = {meetup_id} ORDER BY \"order\""
    )
    .select()
    .await?
    .iter()
    .map(|row| text(row, "id"))
    .collect();
    let image_id = db::query!(
        "SELECT CAST(id AS TEXT) AS id FROM images WHERE imageable_id = {meetup_id} AND imageable_type = 'App\\Models\\Meetup'"
    )
    .select()
    .await?
    .iter()
    .map(|row| text(row, "id"))
    .next()
    .unwrap();
    app.put(format!("/admin/meetups/{id}"))
        .acting_as(&admin)
        .form(pairs(&[
            ("title", "Compat Night"),
            ("slug", "compat-night"),
            ("description", description),
            ("what_to_expect", "<ul><li><p>Pizza</p></li></ul>"),
            ("location", "Albany, NY"),
            ("latitude", "42.6525793"),
            ("longitude", "-73.7562317"),
            ("starts_at", "2027-03-11T18:30"),
            ("status", "published"),
            ("tags[0]", "5"),
            ("tags[1]", "1"),
            ("schedule_items[0][id]", &item_ids[1]),
            ("schedule_items[0][time]", "6:30 PM"),
            ("schedule_items[0][title]", "Talks"),
            ("images[0][id]", &image_id),
            ("images[0][alt]", "The whole room"),
        ]))
        .await
        .assert_redirect_to(format!("/admin/meetups/{id}/edit"));

    let row = meetup_row("compat-night").await?;
    assert_eq!(text(&row, "status"), "published");
    assert_eq!(text(&row, "starts_at"), "2027-03-11 18:30:00");
    assert_eq!(text(&row, "ends_at"), "NULL");
    assert_eq!(text(&row, "contact_email"), "NULL");
    assert_eq!(text(&row, "what_to_expect"), "<ul><li><p>Pizza</p></li></ul>");
    let (tags, items, images) = relations(&id).await?;
    assert_eq!(tags, ["1", "5"]);
    assert_eq!(
        items,
        ["6:30 PM|Talks|NULL|1"],
        "the dropped item is deleted and the kept one keeps its row"
    );
    assert_eq!(images, [format!("App\\Models\\Meetup|{path}|The whole room|0")]);

    // The edit page reads the rows back.
    app.get(format!("/admin/meetups/{id}/edit"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("meetup.starts_at", "2027-03-11T18:30:00")
        .equals("meetup.status", "published")
        .equals("meetup.tags", json!([1, 5]))
        .equals("meetup.images.0.path", path.as_str());

    // Duplicate across the March 14 daylight saving change: same wall-clock time, a draft.
    app.post(format!("/admin/meetups/{id}/duplicates"))
        .acting_as(&admin)
        .await
        .assert_redirect();
    let copy = meetup_row("compat-night-2027-03-18").await?;
    let copy_id = text(&copy, "id");
    assert_eq!(text(&copy, "status"), "draft");
    assert_eq!(text(&copy, "starts_at"), "2027-03-18 18:30:00");
    assert_eq!(text(&copy, "description"), description);
    assert_eq!(
        relations(&copy_id).await?,
        relations(&id).await?,
        "the copy has the same tags, schedule, and images"
    );

    // Delete both: their tags, schedule, and images go with them, and the shared file stays.
    for meetup in [&copy_id, &id] {
        app.delete(format!("/admin/meetups/{meetup}"))
            .acting_as(&admin)
            .await
            .assert_redirect_to("/admin/meetups");
        assert_eq!(relations(meetup).await?, (vec![], vec![], vec![]));
    }
    let left = db::query!("SELECT CAST(COUNT(*) AS TEXT) AS left FROM meetups WHERE slug LIKE 'compat-night%'")
        .select()
        .await?;
    assert_eq!(text(&left[0], "left"), "0");

    Ok(())
}

/// Saving a meetup the PHP app created, untouched, leaves its rows as they were, apart from the
/// schedule's `order`, which Filament's repeater also renumbers from 1 on every save. The gallery
/// keeps its order from 0 and its stored paths.
#[laravel::test(app = compat_app)]
async fn saving_a_php_meetup_unchanged_keeps_its_rows(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let _http = client::fake().prevent_stray_requests();
    let admin = admin().await?;
    let before = meetup_row("wednesday-happy-hour").await?;
    let id = text(&before, "id");
    let relations_before = relations(&id).await?;

    let page = app.get(format!("/admin/meetups/{id}/edit")).acting_as(&admin).await;
    let props = page.assert_inertia().prop("meetup").cloned().unwrap();
    let mut form = vec![];
    for field in [
        "title",
        "slug",
        "description",
        "what_to_expect",
        "location",
        "latitude",
        "longitude",
        "starts_at",
        "ends_at",
        "status",
        "contact_email",
    ] {
        let value = &props[field];
        form.push((
            field.to_owned(),
            value.as_str().map_or_else(
                || {
                    if value.is_null() {
                        String::new()
                    } else {
                        value.to_string()
                    }
                },
                str::to_owned,
            ),
        ));
    }
    for (index, tag) in props["tags"].as_array().unwrap().iter().enumerate() {
        form.push((format!("tags[{index}]"), tag.to_string()));
    }
    for (index, item) in props["schedule_items"].as_array().unwrap().iter().enumerate() {
        for field in ["id", "time", "title", "note"] {
            let value = &item[field];
            let value = value.as_str().map_or_else(
                || {
                    if value.is_null() {
                        String::new()
                    } else {
                        value.to_string()
                    }
                },
                str::to_owned,
            );
            form.push((format!("schedule_items[{index}][{field}]"), value));
        }
    }
    for (index, image) in props["images"].as_array().unwrap().iter().enumerate() {
        form.push((format!("images[{index}][id]"), image["id"].to_string()));
        form.push((
            format!("images[{index}][alt]"),
            image["alt"].as_str().unwrap_or_default().to_owned(),
        ));
    }

    app.put(format!("/admin/meetups/{id}"))
        .acting_as(&admin)
        .form(form)
        .await
        .assert_redirect_to(format!("/admin/meetups/{id}/edit"));

    let after = meetup_row("wednesday-happy-hour").await?;
    for column in [
        "title",
        "status",
        "description",
        "what_to_expect",
        "starts_at",
        "ends_at",
        "latitude",
        "longitude",
        "contact_email",
    ] {
        assert_eq!(text(&after, column), text(&before, column), "`{column}` changed");
    }
    let (tags, items, images) = relations(&id).await?;
    assert_eq!(tags, relations_before.0);
    assert_eq!(images, relations_before.2);
    let renumbered: Vec<String> = relations_before
        .1
        .iter()
        .enumerate()
        .map(|(position, item)| format!("{}|{}", item.rsplit_once('|').unwrap().0, position + 1))
        .collect();
    assert_eq!(items, renumbered);

    Ok(())
}

/// The gallery's rust_* tables hold meetup ids but no constraint the PHP app could trip over: an
/// admin from the PHP fixture uploads photos into an album, linked to a PHP meetup, and when that
/// meetup is deleted (as the PHP app's Filament panel does) the photos stay, unlinked.
#[laravel::test(app = compat_app)]
async fn gallery_photos_link_to_php_meetups_and_survive_their_deletion(app: Application) -> laravel::Result<()> {
    if !has_fixture() {
        return Ok(());
    }
    let disk = storage::fake("public")?;
    let admin = admin().await?;
    let wednesday: i64 = text(&meetup_row("wednesday-happy-hour").await?, "id").parse()?;

    app.post("/admin/meetups")
        .acting_as(&admin)
        .form(pairs(&[
            ("title", "Gallery Night"),
            ("slug", "gallery-night"),
            ("description", "<p>Photos.</p>"),
            ("location", "Albany, NY"),
            ("latitude", "42.6525793"),
            ("longitude", "-73.7562317"),
            ("starts_at", "2027-04-01T18:00"),
            ("status", "published"),
        ]))
        .await
        .assert_redirect();
    let night: i64 = text(&meetup_row("gallery-night").await?, "id").parse()?;

    app.post("/admin/albums")
        .acting_as(&admin)
        .form(pairs(&[
            ("title", "Compat album"),
            ("slug", "compat-album"),
            ("meetup_id", &night.to_string()),
            ("published", "1"),
        ]))
        .await
        .assert_redirect();
    let album: i64 = text(
        &db::query!("SELECT CAST(id AS TEXT) AS id FROM rust_gallery_albums WHERE slug = 'compat-album'")
            .select()
            .await?[0],
        "id",
    )
    .parse()?;

    // The browser sends the files to the bucket itself, with keys the app issued.
    let issued = app
        .post("/admin/photos/uploads")
        .acting_as(&admin)
        .json(json!({ "count": 2 }))
        .await;
    let keys: Vec<[String; 2]> = issued.json()["uploads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|upload| ["photo", "thumbnail"].map(|name| upload[name]["path"].as_str().unwrap().to_owned()))
        .collect();
    for key in keys.iter().flatten() {
        disk.put(key, b"\xFF\xD8\xFF\xE0jpeg\xFF\xD9".as_slice()).await?;
    }
    let photo = |keys: &[String; 2], alt: &str, meetup: i64, taken_on: Option<&str>| {
        json!({
            "photos": [{ "path": keys[0], "thumbnail_path": keys[1], "width": 2400, "height": 1600, "alt": alt }],
            "album_id": album, "meetup_id": meetup, "taken_on": taken_on, "published": true,
        })
    };
    app.post("/admin/photos")
        .acting_as(&admin)
        .json(photo(&keys[0], "At the bar", wednesday, Some("2026-11-18")))
        .await
        .assert_redirect_to(format!("/admin/albums/{album}/edit"));
    app.post("/admin/photos")
        .acting_as(&admin)
        .json(photo(&keys[1], "At the venue", night, None))
        .await
        .assert_redirect();

    let photos = db::query!(
        "SELECT CAST(id AS TEXT) AS id, path, CAST(meetup_id AS TEXT) AS meetup_id, CAST(taken_on AS TEXT) AS taken_on
        FROM rust_gallery_photos WHERE album_id = {album} ORDER BY id"
    )
    .select()
    .await?;
    assert_eq!(photos.len(), 2);
    assert_eq!(text(&photos[0], "meetup_id"), wednesday.to_string());
    assert_eq!(text(&photos[0], "taken_on"), "2026-11-18");
    disk.assert_exists(&text(&photos[0], "path")).await;

    for url in [
        format!("/admin/albums/{album}/edit"),
        format!("/admin/photos/{}/edit", text(&photos[0], "id")),
    ] {
        app.get(&url).acting_as(&admin).await.assert_ok();
    }
    app.get("/gallery/compat-album")
        .await
        .assert_ok()
        .assert_see("At the bar")
        .assert_see_html(r#"data-meetup-url="/events/wednesday-happy-hour""#)
        .assert_see_html(r#"data-meetup-url="/events/gallery-night""#);

    // The PHP app deletes a meetup with plain SQL cascades, so the photos' foreign key must let go.
    db::query!("DELETE FROM meetups WHERE id = {night}").delete().await?;
    let venue_photo: i64 = text(&photos[1], "id").parse()?;
    let unlinked =
        db::query!("SELECT CAST(meetup_id AS TEXT) AS meetup_id FROM rust_gallery_photos WHERE id = {venue_photo}")
            .select()
            .await?;
    assert_eq!(text(&unlinked[0], "meetup_id"), "NULL", "the photo outlives its meetup");
    app.get("/gallery/compat-album")
        .await
        .assert_ok()
        .assert_see("At the venue");

    Ok(())
}
