//! The photo gallery: admins upload, edit, reorder, and delete photos and albums, and `/gallery`
//! shows the published ones.

use std::io::Cursor;

use app::models::{GalleryAlbum, GalleryPhoto, Meetup, User};
use image::{DynamicImage, ImageFormat};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    User::factory().admin().create().await
}

async fn album(title: &str, slug: &str, published: bool) -> laravel::Result<GalleryAlbum> {
    create!(GalleryAlbum::factory() { title, slug, published }).await
}

async fn photo(alt: &str, album: Option<&GalleryAlbum>, published: bool) -> laravel::Result<GalleryPhoto> {
    create!(GalleryPhoto::factory() { alt, album_id: album.map(|album| album.id), published }).await
}

/// A JPEG whose EXIF says "rotate a quarter turn" and carries a GPS position.
fn jpeg_with_location(width: u32, height: u32) -> Vec<u8> {
    let mut jpeg = Cursor::new(Vec::new());
    DynamicImage::new_rgb8(width, height)
        .write_to(&mut jpeg, ImageFormat::Jpeg)
        .unwrap();
    let jpeg = jpeg.into_inner();

    let mut exif = b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0".to_vec();
    exif.extend_from_slice(b"GPSLatitude 42.6526 N");
    let length = u16::try_from(exif.len() + 2).unwrap().to_be_bytes();

    let mut with_exif = jpeg[..2].to_vec();
    with_exif.extend_from_slice(&[0xFF, 0xE1, length[0], length[1]]);
    with_exif.extend_from_slice(&exif);
    with_exif.extend_from_slice(&jpeg[2..]);
    with_exif
}

#[laravel::test]
async fn only_admins_manage_the_gallery(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let member = User::factory().create().await?;
    let photo = photo("A photo", None, true).await?;
    let album = album("Album", "album", true).await?;

    for url in [
        "/admin/photos".to_owned(),
        "/admin/photos/create".to_owned(),
        format!("/admin/photos/{}/edit", photo.id),
        "/admin/albums".to_owned(),
        "/admin/albums/create".to_owned(),
        format!("/admin/albums/{}/edit", album.id),
    ] {
        app.get(&url).await.assert_redirect_to("/admin/login");
        app.get(&url).acting_as(&member).await.assert_forbidden();
        app.get(&url).acting_as(&admin().await?).await.assert_ok();
    }

    app.post("/admin/photos")
        .acting_as(&member)
        .attach("photos[0][file]", Attachment::fake_image("a.png", 64, 48))
        .form([("photos[0][alt]", "Nope")])
        .await
        .assert_forbidden();
    app.delete(format!("/admin/photos/{}", photo.id))
        .acting_as(&member)
        .await
        .assert_forbidden();
    assert!(GalleryPhoto::find(photo.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn admins_upload_several_photos_at_once(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let album = album("Build night", "build-night", true).await?;
    let meetup = Meetup::factory().create().await?;
    let existing = create!(GalleryPhoto::factory() { album_id: Some(album.id), sort_order: 4 }).await?;

    app.post("/admin/photos")
        .acting_as(&admin().await?)
        .attach("photos[0][file]", Attachment::fake_image("first.png", 3000, 100))
        .attach("photos[1][file]", Attachment::fake_image("second.png", 800, 600))
        .form([
            ("photos[0][alt]", "The room filling up"),
            ("photos[0][caption]", "Doors at six"),
            ("photos[1][alt]", "Demo time"),
            ("album_id", &album.id.to_string()),
            ("meetup_id", &meetup.id.to_string()),
            ("taken_on", "2026-11-18"),
            ("published", "1"),
        ])
        .await
        .assert_redirect_to(format!("/admin/albums/{}/edit", album.id));

    let photos = album
        .photos()
        .filter(GalleryPhoto::id.ne(existing.id))
        .order_by(GalleryPhoto::id)
        .get()
        .await?;
    assert_eq!(photos.len(), 2);
    let [first, second] = &photos[..] else { unreachable!() };
    assert_eq!(
        (first.alt.as_str(), first.caption.as_deref()),
        ("The room filling up", Some("Doors at six"))
    );
    assert_eq!((second.alt.as_str(), second.caption.as_deref()), ("Demo time", None));
    assert_eq!(
        (first.sort_order, second.sort_order),
        (5, 6),
        "new photos go after the album's last"
    );
    assert_eq!(first.meetup_id, Some(meetup.id));
    assert_eq!(
        first.taken_on.map(|date| date.to_string()).as_deref(),
        Some("2026-11-18")
    );
    assert!(first.published);

    assert!(
        first.path.starts_with("gallery/") && first.path.ends_with(".png"),
        "{}",
        first.path
    );
    assert!(
        first.thumbnail_path.starts_with("gallery/thumbs/"),
        "{}",
        first.thumbnail_path
    );
    assert_eq!((first.width, first.height), (2400, 80), "wide photos are scaled down");
    let thumbnail = image::load_from_memory(&disk.get(&first.thumbnail_path).await?).unwrap();
    assert_eq!(thumbnail.width(), 640);
    let untouched = image::load_from_memory(&disk.get(&second.path).await?).unwrap();
    assert_eq!(untouched.width(), 800, "small photos aren't enlarged");

    Ok(())
}

#[laravel::test]
async fn uploads_lose_their_metadata_and_keep_their_orientation(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;

    app.post("/admin/photos")
        .acting_as(&admin().await?)
        .attach(
            "photos[0][file]",
            Attachment::from_data(jpeg_with_location(64, 32), "phone.jpg"),
        )
        .form([("photos[0][alt]", "From a phone")])
        .await
        .assert_redirect();

    let photo = GalleryPhoto::query().first_or_fail().await?;
    assert!(photo.path.ends_with(".jpg"), "{}", photo.path);
    for path in [&photo.path, &photo.thumbnail_path] {
        let stored = disk.get(path).await?;
        let text = String::from_utf8_lossy(&stored);
        assert!(
            !text.contains("Exif") && !text.contains("GPSLatitude"),
            "{path} kept its metadata"
        );
        assert!(
            !stored.windows(4).any(|window| window == [0xFF, 0xE1, 0, 0]),
            "{path} has an EXIF segment"
        );
    }
    assert_eq!(
        (photo.width, photo.height),
        (32, 64),
        "the rotation the metadata asked for is applied before it's dropped"
    );

    Ok(())
}

#[laravel::test]
async fn uploads_need_images_and_alt_text(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let admin = admin().await?;

    app.post("/admin/photos")
        .acting_as(&admin)
        .attach("photos[0][file]", Attachment::fake("notes.pdf", 10))
        .form([("photos[0][alt]", "Not a photo")])
        .await
        .assert_invalid(&["photos.0.file"]);

    app.post("/admin/photos")
        .acting_as(&admin)
        .attach("photos[0][file]", Attachment::fake_image("a.png", 64, 48))
        .await
        .assert_invalid(&["photos.0.alt"]);

    app.post("/admin/photos")
        .acting_as(&admin)
        .await
        .assert_invalid(&["photos"]);

    // A file that passes as an image by its type but can't be decoded stores nothing, not even the
    // photos before it.
    app.post("/admin/photos")
        .acting_as(&admin)
        .attach("photos[0][file]", Attachment::fake_image("good.png", 64, 48))
        .attach(
            "photos[1][file]",
            Attachment::from_data(b"\x89PNG\r\n\x1a\nnot really".to_vec(), "bad.png"),
        )
        .form([("photos[0][alt]", "Good"), ("photos[1][alt]", "Bad")])
        .await
        .assert_invalid(&["photos.1.file"]);
    assert_eq!(GalleryPhoto::query().count().await?, 0);
    disk.assert_missing("gallery").await;

    Ok(())
}

#[laravel::test]
async fn admins_edit_a_photo(app: Application) -> laravel::Result<()> {
    let album = album("Build night", "build-night", true).await?;
    let photo = photo("Old alt", None, false).await?;

    app.put(format!("/admin/photos/{}", photo.id))
        .acting_as(&admin().await?)
        .form([
            ("alt", "New alt"),
            ("caption", "A caption"),
            ("album_id", &album.id.to_string()),
            ("taken_on", "2026-10-01"),
            ("sort_order", "7"),
            ("published", "1"),
        ])
        .await
        .assert_redirect_to(format!("/admin/photos/{}/edit", photo.id));

    let saved = GalleryPhoto::find_or_fail(photo.id).await?;
    assert_eq!(
        (saved.alt.as_str(), saved.caption.as_deref()),
        ("New alt", Some("A caption"))
    );
    assert_eq!(
        (saved.album_id, saved.sort_order, saved.published),
        (Some(album.id), 7, true)
    );

    app.put(format!("/admin/photos/{}", photo.id))
        .acting_as(&admin().await?)
        .form([("alt", ""), ("published", "1")])
        .await
        .assert_invalid(&["alt"]);

    Ok(())
}

#[laravel::test]
async fn publishing_and_unpublishing_a_photo(app: Application) -> laravel::Result<()> {
    let photo = photo("Toggled", None, false).await?;
    let admin = admin().await?;

    app.post(format!("/admin/photos/{}/publication", photo.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(GalleryPhoto::find_or_fail(photo.id).await?.published);

    app.delete(format!("/admin/photos/{}/publication", photo.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(!GalleryPhoto::find_or_fail(photo.id).await?.published);

    Ok(())
}

#[laravel::test]
async fn deleting_a_photo_deletes_its_files_and_nothing_else(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    disk.put("avatars/ada.png", "avatar").await?;
    disk.put("meetup-images/bar.jpg", "meetup").await?;
    let admin = admin().await?;
    app.post("/admin/photos")
        .acting_as(&admin)
        .attach("photos[0][file]", Attachment::fake_image("a.png", 64, 48))
        .attach("photos[1][file]", Attachment::fake_image("b.png", 64, 48))
        .form([("photos[0][alt]", "A"), ("photos[1][alt]", "B")])
        .await
        .assert_redirect();
    let photos = GalleryPhoto::query().order_by(GalleryPhoto::id).get().await?;
    let [a, b] = &photos[..] else { unreachable!() };
    disk.assert_exists(&a.path).await;
    disk.assert_exists(&a.thumbnail_path).await;

    app.delete(format!("/admin/photos/{}", a.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert!(GalleryPhoto::find(a.id).await?.is_none());
    disk.assert_missing(&a.path).await;
    disk.assert_missing(&a.thumbnail_path).await;
    disk.assert_exists(&b.path).await;
    disk.assert_exists("avatars/ada.png").await;
    disk.assert_exists("meetup-images/bar.jpg").await;

    Ok(())
}

#[laravel::test]
async fn unpublished_photos_stay_off_the_site(app: Application) -> laravel::Result<()> {
    let published_album = album("Open album", "open-album", true).await?;
    let draft_album = album("Draft album", "draft-album", false).await?;
    photo("Loose published shot", None, true).await?;
    photo("Loose draft shot", None, false).await?;
    photo("Open album published shot", Some(&published_album), true).await?;
    photo("Open album draft shot", Some(&published_album), false).await?;
    photo("Draft album published shot", Some(&draft_album), true).await?;

    app.get("/gallery")
        .await
        .assert_ok()
        .assert_see("Loose published shot")
        .assert_see("Open album")
        .assert_dont_see("Loose draft shot")
        .assert_dont_see("Open album draft shot")
        .assert_dont_see("Draft album")
        .assert_dont_see("Draft album published shot");

    app.get("/gallery/open-album")
        .await
        .assert_ok()
        .assert_see("Open album published shot")
        .assert_dont_see("Open album draft shot")
        .assert_dont_see("Loose published shot");

    app.get("/gallery/draft-album").await.assert_not_found();
    app.get("/gallery/nonexistent").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_gallery_has_an_empty_state_and_hides_albums_without_published_photos(
    app: Application,
) -> laravel::Result<()> {
    app.get("/gallery").await.assert_ok().assert_see("No photos yet");

    let empty = album("Empty album", "empty-album", true).await?;
    photo("Hidden in a published album", Some(&empty), false).await?;

    app.get("/gallery")
        .await
        .assert_see("No photos yet")
        .assert_dont_see("Empty album");
    app.get("/gallery/empty-album")
        .await
        .assert_ok()
        .assert_see("No photos in this album yet");

    Ok(())
}

#[laravel::test]
async fn photos_show_their_caption_and_a_published_meetups_link(app: Application) -> laravel::Result<()> {
    let published = create!(Meetup::factory() { title: "Wednesday Happy Hour", slug: "wednesday-happy-hour" }).await?;
    let draft = Meetup::factory().draft().create().await?;
    create!(GalleryPhoto::factory() {
        alt: "Linked photo", caption: "Pizza arrives", meetup_id: Some(published.id)
    })
    .await?;
    create!(GalleryPhoto::factory() { alt: "Unlinked photo", meetup_id: Some(draft.id) }).await?;

    let page = app.get("/gallery").await;
    page.assert_see("Pizza arrives");
    page.assert_see_html(r#"data-meetup-url="/events/wednesday-happy-hour""#);
    page.assert_see_html(r#"data-meetup-url="""#);
    page.assert_dont_see(&draft.title);

    Ok(())
}

#[laravel::test]
async fn the_loose_photos_are_paginated(app: Application) -> laravel::Result<()> {
    for number in 1..=25 {
        photo(&format!("Snapshot {number:02}"), None, true).await?;
    }

    app.get("/gallery")
        .await
        .assert_see("Snapshot 24")
        .assert_dont_see("Snapshot 25")
        .assert_see("photos_page=2");
    app.get("/gallery?photos_page=2")
        .await
        .assert_see("Snapshot 25")
        .assert_dont_see("Snapshot 01");

    Ok(())
}

#[laravel::test]
async fn an_album_shows_its_chosen_cover_else_its_first_photo(app: Application) -> laravel::Result<()> {
    let album = album("Cover test", "cover-test", true).await?;
    create!(GalleryPhoto::factory() { album_id: Some(album.id), sort_order: 1, thumbnail_path: "gallery/thumbs/first.jpg" }).await?;
    let second = create!(GalleryPhoto::factory() { album_id: Some(album.id), sort_order: 2, thumbnail_path: "gallery/thumbs/second.jpg" }).await?;
    let hidden = create!(GalleryPhoto::factory() {
        album_id: Some(album.id), published: false, sort_order: 0, thumbnail_path: "gallery/thumbs/hidden.jpg"
    })
    .await?;
    let admin = admin().await?;

    app.get("/gallery")
        .await
        .assert_see("gallery/thumbs/first.jpg")
        .assert_see("2 photos");

    app.put(format!("/admin/albums/{}/cover", album.id))
        .acting_as(&admin)
        .form([("photo_id", second.id.to_string())])
        .await
        .assert_redirect();
    app.get("/gallery")
        .await
        .assert_see("gallery/thumbs/second.jpg")
        .assert_dont_see("gallery/thumbs/first.jpg");

    // A cover that has since been unpublished falls back to the first photo, and it can't be chosen from elsewhere.
    app.put(format!("/admin/albums/{}/cover", album.id))
        .acting_as(&admin)
        .form([("photo_id", hidden.id.to_string())])
        .await
        .assert_redirect();
    app.get("/gallery")
        .await
        .assert_see("gallery/thumbs/first.jpg")
        .assert_dont_see("gallery/thumbs/hidden.jpg");

    let elsewhere = photo("Elsewhere", None, true).await?;
    app.put(format!("/admin/albums/{}/cover", album.id))
        .acting_as(&admin)
        .form([("photo_id", elsewhere.id.to_string())])
        .await
        .assert_invalid(&["photo_id"]);
    assert_eq!(
        GalleryAlbum::find_or_fail(album.id).await?.cover_photo_id,
        Some(hidden.id)
    );

    Ok(())
}

#[laravel::test]
async fn deleting_an_album_keeps_its_photos_and_files(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let admin = admin().await?;
    let open = album("Open", "open", true).await?;
    let draft = album("Draft", "draft", false).await?;
    app.post("/admin/photos")
        .acting_as(&admin)
        .attach("photos[0][file]", Attachment::fake_image("a.png", 64, 48))
        .form([
            ("photos[0][alt]", "In the open album"),
            ("album_id", &open.id.to_string()),
            ("published", "1"),
        ])
        .await
        .assert_redirect();
    let in_draft = create!(GalleryPhoto::factory() { album_id: Some(draft.id), published: true }).await?;
    let open_photo = GalleryPhoto::query()
        .filter(GalleryPhoto::album_id.eq(Some(open.id)))
        .first_or_fail()
        .await?;
    app.put(format!("/admin/albums/{}/cover", open.id))
        .acting_as(&admin)
        .form([("photo_id", open_photo.id.to_string())])
        .await
        .assert_redirect();

    app.delete(format!("/admin/albums/{}", open.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/albums");
    app.delete(format!("/admin/albums/{}", draft.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/albums");

    assert!(GalleryAlbum::find(open.id).await?.is_none());
    let kept = GalleryPhoto::find_or_fail(open_photo.id).await?;
    assert_eq!(
        (kept.album_id, kept.published),
        (None, true),
        "the photo stays, without its album"
    );
    disk.assert_exists(&kept.path).await;
    disk.assert_exists(&kept.thumbnail_path).await;
    app.get("/gallery")
        .await
        .assert_see("In the open album")
        .assert_dont_see("/gallery/open");

    let from_draft = GalleryPhoto::find_or_fail(in_draft.id).await?;
    assert_eq!(from_draft.album_id, None);
    assert!(
        !from_draft.published,
        "a photo hidden by a draft album doesn't go live when the album is deleted"
    );

    Ok(())
}

#[laravel::test]
async fn admins_create_and_edit_albums(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let meetup = Meetup::factory().create().await?;
    album("Taken", "taken", true).await?;

    app.post("/admin/albums")
        .acting_as(&admin)
        .form([("title", "Hack night"), ("slug", "taken"), ("published", "1")])
        .await
        .assert_invalid(&["slug"]);

    app.post("/admin/albums")
        .acting_as(&admin)
        .form([
            ("title", "Hack night"),
            ("slug", "hack-night"),
            ("description", "Laptops and pizza."),
            ("meetup_id", &meetup.id.to_string()),
            ("sort_order", "3"),
        ])
        .await
        .assert_redirect();
    let created = GalleryAlbum::query()
        .filter(GalleryAlbum::slug.eq("hack-night"))
        .first_or_fail()
        .await?;
    assert_eq!(
        (created.meetup_id, created.sort_order, created.published),
        (Some(meetup.id), 3, false)
    );

    app.put(format!("/admin/albums/{}", created.id))
        .acting_as(&admin)
        .form([("title", "Hack night!"), ("slug", "hack-night"), ("published", "1")])
        .await
        .assert_redirect_to(format!("/admin/albums/{}/edit", created.id));
    let saved = GalleryAlbum::find_or_fail(created.id).await?;
    assert_eq!(
        (saved.title.as_str(), saved.published, saved.meetup_id),
        ("Hack night!", true, None)
    );

    Ok(())
}

#[laravel::test]
async fn photos_move_up_and_down_within_their_album(app: Application) -> laravel::Result<()> {
    let album = album("Ordered", "ordered", true).await?;
    let a = create!(GalleryPhoto::factory() { alt: "A", album_id: Some(album.id), sort_order: 1 }).await?;
    let b = create!(GalleryPhoto::factory() { alt: "B", album_id: Some(album.id), sort_order: 1 }).await?;
    let c = create!(GalleryPhoto::factory() { alt: "C", album_id: Some(album.id), sort_order: 9 }).await?;
    let loose = create!(GalleryPhoto::factory() { alt: "Loose", sort_order: 1 }).await?;
    let admin = admin().await?;

    let order = async || -> laravel::Result<Vec<u64>> {
        Ok(album
            .photos()
            .order_by(GalleryPhoto::sort_order)
            .order_by(GalleryPhoto::id)
            .get()
            .await?
            .into_iter()
            .map(|photo| photo.id)
            .collect())
    };
    assert_eq!(order().await?, [a.id, b.id, c.id]);

    app.post(format!("/admin/photos/{}/moves", c.id))
        .acting_as(&admin)
        .form([("direction", "up")])
        .await
        .assert_redirect();
    assert_eq!(order().await?, [a.id, c.id, b.id]);

    app.post(format!("/admin/photos/{}/moves", a.id))
        .acting_as(&admin)
        .form([("direction", "up")])
        .await
        .assert_redirect();
    assert_eq!(order().await?, [a.id, c.id, b.id], "the first photo can't move up");

    app.post(format!("/admin/photos/{}/moves", a.id))
        .acting_as(&admin)
        .form([("direction", "down")])
        .await
        .assert_redirect();
    assert_eq!(order().await?, [c.id, a.id, b.id]);
    assert_eq!(
        GalleryPhoto::find_or_fail(loose.id).await?.sort_order,
        1,
        "other groups are untouched"
    );

    app.post(format!("/admin/photos/{}/moves", a.id))
        .acting_as(&admin)
        .form([("direction", "sideways")])
        .await
        .assert_invalid(&["direction"]);

    Ok(())
}

#[laravel::test]
async fn deleting_the_cover_photo_clears_the_choice(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let album = album("Cover gone", "cover-gone", true).await?;
    let cover = create!(GalleryPhoto::factory() { album_id: Some(album.id) }).await?;
    let other = create!(GalleryPhoto::factory() { album_id: Some(album.id) }).await?;
    let admin = admin().await?;
    app.put(format!("/admin/albums/{}/cover", album.id))
        .acting_as(&admin)
        .form([("photo_id", cover.id.to_string())])
        .await
        .assert_redirect();

    app.delete(format!("/admin/photos/{}", cover.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert_eq!(GalleryAlbum::find_or_fail(album.id).await?.cover_photo_id, None);
    assert!(GalleryPhoto::find(other.id).await?.is_some());

    Ok(())
}
