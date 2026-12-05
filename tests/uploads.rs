//! Photos and post images go from the browser straight to the bucket with signed URLs. The app
//! issues the keys, and checks what arrived when the photo or post is saved. The fake `public` disk
//! stands in for the bucket: a test "uploads" by putting a file at an issued key.

use app::models::{GalleryPhoto, PendingUpload, Post, User};
use laravel::model::create;
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::Value;

const JPEG: &[u8] = b"\xFF\xD8\xFF\xE0 a small photo \xFF\xD9";
const MEGABYTE: usize = 1024 * 1024;

async fn admin() -> laravel::Result<User> {
    User::factory().admin().create().await
}

/// The keys of `count` photos and their thumbnails the admin was issued.
async fn issue_photos(app: &Application, admin: &User, count: u8) -> Vec<(String, String)> {
    let response = app
        .post("/admin/photos/uploads")
        .acting_as(admin)
        .json(json!({ "count": count }))
        .await;
    response.assert_ok();

    response.json()["uploads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|upload| {
            (
                upload["photo"]["path"].as_str().unwrap().to_owned(),
                upload["thumbnail"]["path"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// A photo as the browser sends it back once its files are uploaded.
fn saved(path: &str, thumbnail_path: &str, alt: &str) -> Value {
    json!({ "path": path, "thumbnail_path": thumbnail_path, "width": 2400, "height": 1600, "alt": alt })
}

async fn put_photo(disk: &FakeDisk, keys: &(String, String)) -> laravel::Result<()> {
    disk.put(&keys.0, JPEG).await?;
    disk.put(&keys.1, JPEG).await
}

#[laravel::test]
async fn only_admins_get_gallery_upload_urls(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.post("/admin/photos/uploads")
        .json(json!({ "count": 1 }))
        .await
        .assert_redirect_to("/admin/login");
    app.post("/admin/photos/uploads")
        .acting_as(&member)
        .json(json!({ "count": 1 }))
        .await
        .assert_forbidden();
    assert_eq!(PendingUpload::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn gallery_upload_urls_are_for_random_keys_that_expire_in_ten_minutes(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let admin = admin().await?;

    let response = app
        .post("/admin/photos/uploads")
        .acting_as(&admin)
        .json(json!({ "count": 2 }))
        .await;
    response.assert_ok();

    let uploads = response.json()["uploads"].as_array().unwrap().clone();
    assert_eq!(uploads.len(), 2);
    let now = laravel::now().timestamp().as_second();
    let mut keys = Vec::new();
    for upload in &uploads {
        for (name, directory) in [("photo", "gallery/"), ("thumbnail", "gallery/thumbs/")] {
            let target = &upload[name];
            let path = target["path"].as_str().unwrap();
            assert!(path.starts_with(directory) && path.ends_with(".jpg"), "{path}");
            assert_eq!(path[directory.len()..].len(), 32 + ".jpg".len(), "a random key: {path}");
            assert_eq!(target["method"], "PUT");
            assert_eq!(target["headers"]["content-type"], "image/jpeg");

            let url = target["url"].as_str().unwrap();
            let expires: i64 = url
                .split(['?', '&'])
                .find_map(|part| part.strip_prefix("expires="))
                .and_then(|expires| expires.parse().ok())
                .unwrap_or_else(|| panic!("no expiry in {url}"));
            assert!(
                (now + 9 * 60..=now + 10 * 60 + 5).contains(&expires),
                "expires in {}s",
                expires - now
            );
            keys.push(path.to_owned());
        }
    }
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 4, "every key is different");
    assert_eq!(
        PendingUpload::query()
            .filter(PendingUpload::user_id.eq(admin.id))
            .count()
            .await?,
        4
    );

    for count in [0, 21] {
        app.post("/admin/photos/uploads")
            .acting_as(&admin)
            .json(json!({ "count": count }))
            .await
            .assert_invalid(&["count"]);
    }

    Ok(())
}

#[laravel::test]
async fn saving_photos_attaches_the_uploaded_files(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let admin = admin().await?;
    let keys = issue_photos(&app, &admin, 2).await;
    for pair in &keys {
        put_photo(&disk, pair).await?;
    }

    app.post("/admin/photos")
        .acting_as(&admin)
        .json(json!({
            "photos": [saved(&keys[0].0, &keys[0].1, "The room"), saved(&keys[1].0, &keys[1].1, "Demo time")],
            "taken_on": "2026-11-18",
            "published": true,
        }))
        .await
        .assert_redirect_to("/admin/photos");

    let photos = GalleryPhoto::query().order_by(GalleryPhoto::sort_order).get().await?;
    assert_eq!(photos.len(), 2);
    assert_eq!(
        (photos[0].path.as_str(), photos[0].thumbnail_path.as_str()),
        (keys[0].0.as_str(), keys[0].1.as_str())
    );
    assert_eq!(
        (photos[0].alt.as_str(), photos[0].width, photos[0].height),
        ("The room", 2400, 1600)
    );
    assert_eq!((photos[0].sort_order, photos[1].sort_order), (1, 2));
    assert!(photos[0].published);
    assert_eq!(
        photos[0].taken_on.map(|date| date.to_string()).as_deref(),
        Some("2026-11-18")
    );
    assert_eq!(PendingUpload::query().count().await?, 0, "issued keys are used up");
    disk.assert_exists(&keys[0].0).await;

    // A key can't attach a second photo...
    app.post("/admin/photos")
        .acting_as(&admin)
        .json(json!({ "photos": [saved(&keys[0].0, &keys[0].1, "Again")] }))
        .await
        .assert_invalid(&["photos.0.path"]);
    disk.assert_exists(&keys[0].0).await;

    Ok(())
}

#[laravel::test]
async fn saving_rejects_keys_the_app_didnt_issue_and_leaves_their_files_alone(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let admin = admin().await?;
    let other_admin = admin_other().await?;
    disk.put("avatars/ada.png", "avatar").await?;
    disk.put("meetup-images/bar.jpg", "meetup").await?;
    disk.put("gallery/guessed.jpg", JPEG).await?;
    disk.put("gallery/thumbs/guessed.jpg", JPEG).await?;
    let theirs = issue_photos(&app, &other_admin, 1).await.remove(0);
    put_photo(&disk, &theirs).await?;
    let mine = issue_photos(&app, &admin, 1).await.remove(0);
    put_photo(&disk, &mine).await?;

    for (path, thumbnail_path) in [
        ("avatars/ada.png", "meetup-images/bar.jpg"),
        ("gallery/guessed.jpg", "gallery/thumbs/guessed.jpg"),
        (
            "gallery/../avatars/ada.png",
            "gallery/thumbs/../../meetup-images/bar.jpg",
        ),
        (theirs.0.as_str(), theirs.1.as_str()),
        // Mine, but the thumbnail's key is a photo's key: each key is for one purpose...
        (mine.0.as_str(), mine.0.as_str()),
    ] {
        app.post("/admin/photos")
            .acting_as(&admin)
            .json(json!({ "photos": [saved(path, thumbnail_path, "Sneaky")] }))
            .await
            .assert_invalid(&["photos.0.path"]);
    }

    assert_eq!(GalleryPhoto::query().count().await?, 0);
    for existing in [
        "avatars/ada.png",
        "meetup-images/bar.jpg",
        "gallery/guessed.jpg",
        "gallery/thumbs/guessed.jpg",
        &theirs.0,
        &theirs.1,
    ] {
        disk.assert_exists(existing).await;
    }

    Ok(())
}

async fn admin_other() -> laravel::Result<User> {
    User::factory().admin().create().await
}

#[laravel::test]
async fn saving_rejects_a_missing_object(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let admin = admin().await?;
    let keys = issue_photos(&app, &admin, 2).await;
    put_photo(&disk, &keys[0]).await?;
    // The second photo's upload never finished: its thumbnail arrived, the photo didn't.
    disk.put(&keys[1].1, JPEG).await?;

    app.post("/admin/photos")
        .acting_as(&admin)
        .json(json!({
            "photos": [saved(&keys[0].0, &keys[0].1, "Fine"), saved(&keys[1].0, &keys[1].1, "Unfinished")],
        }))
        .await
        .assert_invalid(&["photos.1.path"]);

    assert_eq!(
        GalleryPhoto::query().count().await?,
        0,
        "nothing is saved when a photo isn't ready"
    );
    disk.assert_exists(&keys[0].0).await;
    disk.assert_missing(&keys[1].1).await;

    Ok(())
}

#[laravel::test]
async fn saving_deletes_and_rejects_an_oversized_object(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let admin = admin().await?;
    let keys = issue_photos(&app, &admin, 2).await;
    disk.put(&keys[0].0, vec![0u8; 8 * MEGABYTE + 1]).await?;
    disk.put(&keys[0].1, JPEG).await?;
    disk.put(&keys[1].0, vec![0u8; 8 * MEGABYTE]).await?;
    disk.put(&keys[1].1, vec![0u8; MEGABYTE + 1]).await?;

    app.post("/admin/photos")
        .acting_as(&admin)
        .json(json!({
            "photos": [saved(&keys[0].0, &keys[0].1, "Huge"), saved(&keys[1].0, &keys[1].1, "Huge thumbnail")],
        }))
        .await
        .assert_invalid(&["photos.0.path", "photos.1.path"]);

    assert_eq!(GalleryPhoto::query().count().await?, 0);
    for key in [&keys[0].0, &keys[0].1, &keys[1].0, &keys[1].1] {
        disk.assert_missing(key).await;
    }
    assert_eq!(PendingUpload::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn saving_rejects_an_object_of_the_wrong_type_or_an_expired_key(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let admin = admin().await?;
    let expired = issue_photos(&app, &admin, 1).await.remove(0);
    put_photo(&disk, &expired).await?;
    let mut upload = PendingUpload::query()
        .filter(PendingUpload::path.eq(&expired.0))
        .first_or_fail()
        .await?;
    laravel::model::update!(upload {
        expires_at: app::models::LocalDateTime::from(laravel::now().checked_sub(1.minutes())?)
    })
    .await?;

    app.post("/admin/photos")
        .acting_as(&admin)
        .json(json!({ "photos": [saved(&expired.0, &expired.1, "Too late")] }))
        .await
        .assert_invalid(&["photos.0.path"]);
    assert_eq!(GalleryPhoto::query().count().await?, 0);

    // A key issued for something else, such as a post image, isn't a gallery photo's.
    let post_image = create!(PendingUpload {
        user_id: admin.id,
        kind: app::models::UploadKind::PostImage,
        path: "gallery/other.png",
        content_type: "image/png",
        expires_at: app::models::LocalDateTime::from(laravel::now().checked_add(1.hours())?),
    })
    .await?;
    disk.put(&post_image.path, "png").await?;
    app.post("/admin/photos")
        .acting_as(&admin)
        .json(json!({ "photos": [saved(&post_image.path, &post_image.path, "Wrong kind")] }))
        .await
        .assert_invalid(&["photos.0.path"]);
    assert!(GalleryPhoto::query().first().await?.is_none());

    Ok(())
}

/// Members need a verified email to use the post editor, so that's who gets upload URLs.
#[laravel::test]
async fn verified_members_get_signed_urls_under_their_own_posts_folder(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let ada = create!(User::factory() { name: "Ada Lovelace", username: "ada" }).await?;
    let unverified = User::factory().unverified().create().await?;

    app.post("/posts/image-uploads")
        .json(json!({ "content_type": "image/jpeg" }))
        .await
        .assert_unauthorized();
    app.post("/posts/image-uploads")
        .acting_as(&unverified)
        .json(json!({ "content_type": "image/jpeg" }))
        .await
        .assert_forbidden();
    assert_eq!(PendingUpload::query().count().await?, 0);

    for (content_type, extension) in [("image/jpeg", ".jpg"), ("image/png", ".png")] {
        let response = app
            .post("/posts/image-uploads")
            .acting_as(&ada)
            .json(json!({ "content_type": content_type }))
            .await;
        response.assert_ok();
        let path = response.json()["path"].as_str().unwrap().to_owned();
        assert!(
            path.starts_with(&format!("posts/{}/", ada.id)) && path.ends_with(extension),
            "{path}"
        );
        assert_eq!(response.json()["method"], "PUT");
        assert_eq!(response.json()["headers"]["content-type"], content_type);
        assert!(response.json()["url"].as_str().unwrap().contains("expires="));
    }

    for content_type in ["image/gif", "text/html", "image/svg+xml"] {
        app.post("/posts/image-uploads")
            .acting_as(&ada)
            .header("Accept", "application/json")
            .json(json!({ "content_type": content_type }))
            .await
            .assert_unprocessable();
    }

    Ok(())
}

#[laravel::test]
async fn a_post_image_is_checked_when_the_browser_says_it_arrived(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let ada = create!(User::factory() { name: "Ada Lovelace", username: "ada" }).await?;
    let grace = User::factory().create().await?;
    disk.put("avatars/ada.png", "avatar").await?;
    let complete = async |user: &User, path: &str| {
        app.post("/posts/images")
            .acting_as(user)
            .header("Accept", "application/json")
            .json(json!({ "path": path }))
            .await
    };

    let issue = async |user: &User, content_type: &str| {
        let response = app
            .post("/posts/image-uploads")
            .acting_as(user)
            .json(json!({ "content_type": content_type }))
            .await;
        response.json()["path"].as_str().unwrap().to_owned()
    };

    // A file that arrived is answered with its public URL.
    let png = issue(&ada, "image/png").await;
    disk.put(&png, "png").await?;
    let response = complete(&ada, &png).await;
    response.assert_ok().assert_json_path("path", png.as_str());
    assert!(response.json()["url"].as_str().unwrap().ends_with(&png));

    // A key nobody issued, or someone else's, isn't, and its file stays.
    complete(&ada, "avatars/ada.png").await.assert_unprocessable();
    let graces = issue(&grace, "image/jpeg").await;
    disk.put(&graces, JPEG).await?;
    complete(&ada, &graces).await.assert_unprocessable();
    disk.assert_exists("avatars/ada.png").await;
    disk.assert_exists(&graces).await;

    // An upload that never finished, and one over the size cap, which is deleted.
    let missing = issue(&ada, "image/jpeg").await;
    complete(&ada, &missing).await.assert_unprocessable();
    let huge = issue(&ada, "image/jpeg").await;
    disk.put(&huge, vec![0u8; 10 * MEGABYTE + 1]).await?;
    complete(&ada, &huge).await.assert_unprocessable();
    disk.assert_missing(&huge).await;

    Ok(())
}

#[laravel::test]
async fn a_cover_image_must_be_an_upload_the_member_was_issued(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let ada = create!(User::factory() { name: "Ada Lovelace", username: "ada" }).await?;
    let grace = User::factory().create().await?;
    let issued = app
        .post("/posts/image-uploads")
        .acting_as(&ada)
        .json(json!({ "content_type": "image/jpeg" }))
        .await
        .json()["path"]
        .as_str()
        .unwrap()
        .to_owned();
    disk.put(&issued, JPEG).await?;

    let response = app
        .post("/posts")
        .acting_as(&ada)
        .json(json!({ "title": "Covers", "cover_image_path": "avatars/someone-else.png" }))
        .await;
    let id = response.json()["id"].as_u64().unwrap();
    assert_eq!(Post::find_or_fail(id).await?.cover_image_path, None);

    // Under her own folder, but a key the app never issued.
    let guessed = format!("posts/{}/guessed.jpg", ada.id);
    app.put(format!("/posts/{id}"))
        .acting_as(&ada)
        .json(json!({ "title": "Covers", "cover_image_path": guessed }))
        .await
        .assert_ok();
    assert_eq!(Post::find_or_fail(id).await?.cover_image_path, None);

    // Someone else's issued key isn't hers to use either.
    let graces = app
        .post("/posts/image-uploads")
        .acting_as(&grace)
        .json(json!({ "content_type": "image/jpeg" }))
        .await
        .json()["path"]
        .as_str()
        .unwrap()
        .to_owned();
    app.put(format!("/posts/{id}"))
        .acting_as(&ada)
        .json(json!({ "title": "Covers", "cover_image_path": graces }))
        .await
        .assert_ok();
    assert_eq!(Post::find_or_fail(id).await?.cover_image_path, None);

    app.put(format!("/posts/{id}"))
        .acting_as(&ada)
        .json(json!({ "title": "Covers", "cover_image_path": issued }))
        .await
        .assert_ok();
    assert_eq!(Post::find_or_fail(id).await?.cover_image_path, Some(issued.clone()));

    // Saving again keeps it, even once the issued record is gone.
    PendingUpload::query()
        .filter(PendingUpload::path.eq(&issued))
        .delete()
        .await?;
    app.put(format!("/posts/{id}"))
        .acting_as(&ada)
        .json(json!({ "title": "Covers again", "cover_image_path": issued }))
        .await
        .assert_ok();
    assert_eq!(Post::find_or_fail(id).await?.cover_image_path, Some(issued));

    Ok(())
}

#[laravel::test]
async fn pruning_deletes_only_stale_uploads_nothing_uses(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let admin = admin().await?;
    let ada = create!(User::factory() { name: "Ada Lovelace", username: "ada" }).await?;
    for path in [
        "gallery/stale.jpg",
        "gallery/fresh.jpg",
        "gallery/used.jpg",
        "gallery/thumbs/used.jpg",
        "posts/1/stale.png",
        "posts/1/cover.jpg",
        "posts/1/inline.jpg",
        "posts/1/old-upload-nobody-issued.jpg",
        "avatars/ada.png",
        "meetup-images/bar.jpg",
    ] {
        disk.put(path, "file").await?;
    }
    let issue = async |user: &User, kind, path: &str, hours_ago: i64| {
        create!(PendingUpload {
            user_id: user.id,
            kind,
            path,
            content_type: "image/jpeg",
            expires_at: app::models::LocalDateTime::from(laravel::now().checked_add(1.hours()).unwrap()),
            created_at: app::models::LocalDateTime::from(laravel::now().checked_sub(hours_ago.hours()).unwrap()),
        })
        .await
    };
    use app::models::UploadKind::{GalleryPhoto as Photo, GalleryThumbnail, PostImage};
    issue(&admin, Photo, "gallery/stale.jpg", 25).await?;
    issue(&admin, Photo, "gallery/fresh.jpg", 23).await?;
    issue(&admin, Photo, "gallery/used.jpg", 30).await?;
    issue(&admin, GalleryThumbnail, "gallery/thumbs/used.jpg", 30).await?;
    issue(&ada, PostImage, "posts/1/stale.png", 48).await?;
    issue(&ada, PostImage, "posts/1/cover.jpg", 48).await?;
    issue(&ada, PostImage, "posts/1/inline.jpg", 48).await?;
    create!(GalleryPhoto::factory() { path: "gallery/used.jpg", thumbnail_path: "gallery/thumbs/used.jpg" }).await?;
    create!(Post::factory() { user_id: ada.id, cover_image_path: Some("posts/1/cover.jpg".to_owned()) }).await?;
    create!(Post::factory() { user_id: ada.id, body: "![shot](https://bucket.example/posts/1/inline.jpg)" }).await?;

    app.command("uploads:prune").await.assert_successful();

    for gone in ["gallery/stale.jpg", "posts/1/stale.png"] {
        disk.assert_missing(gone).await;
    }
    for kept in [
        "gallery/fresh.jpg",
        "gallery/used.jpg",
        "gallery/thumbs/used.jpg",
        "posts/1/cover.jpg",
        "posts/1/inline.jpg",
        "posts/1/old-upload-nobody-issued.jpg",
        "avatars/ada.png",
        "meetup-images/bar.jpg",
    ] {
        disk.assert_exists(kept).await;
    }
    let left: Vec<String> = PendingUpload::query()
        .get()
        .await?
        .into_iter()
        .map(|upload| upload.path)
        .collect();
    assert_eq!(
        left,
        ["gallery/fresh.jpg"],
        "used and abandoned records are cleared, fresh ones wait"
    );

    Ok(())
}
