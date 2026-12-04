//! Image URLs resolve as the PHP app's `Storage::url($image->path)` does on the default disk.

use app::models::{Image, Meetup};
use laravel::model::create;
use laravel::testing::prelude::*;

fn on_a_cloud_bucket() -> Application {
    app::testing::configure()
        .with_env(
            "LARAVEL_CLOUD_DISK_CONFIG",
            r#"[{"disk":"public-bucket","access_key_id":"key","access_key_secret":"secret","bucket":"fls-518",
                "url":"https://fls-518.laravel.cloud/","endpoint":"https://account.r2.cloudflarestorage.com",
                "is_default":true}]"#,
        )
        .create()
}

async fn photo() -> laravel::Result<Image> {
    let meetup = Meetup::factory().create().await?;
    create!(Image {
        imageable: &meetup,
        path: "meetups/wednesday-happy-hour-0.jpg",
    })
    .await
}

/// PHP's default `local` disk has no URL, so Laravel answers `/storage/{path}`, which both apps
/// serve from their public disk.
#[laravel::test]
async fn on_the_local_disk_an_image_is_under_storage(_app: Application) -> laravel::Result<()> {
    assert_eq!(
        photo().await?.url().await?,
        "/storage/meetups/wednesday-happy-hour-0.jpg"
    );

    Ok(())
}

#[laravel::test(app = on_a_cloud_bucket)]
async fn on_a_laravel_cloud_bucket_an_image_is_on_the_buckets_domain(_app: Application) -> laravel::Result<()> {
    assert_eq!(
        photo().await?.url().await?,
        "https://fls-518.laravel.cloud/meetups/wednesday-happy-hour-0.jpg"
    );

    Ok(())
}
