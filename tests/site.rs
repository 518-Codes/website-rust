//! The site shell: error pages render inside the layout, whichever middleware raised them.

use laravel::testing::prelude::*;

#[laravel::test]
async fn unknown_pages_render_the_404_page(app: Application) {
    app.get("/no-such-page")
        .await
        .assert_status(404)
        .assert_see("518.codes")
        .assert_see("› code of conduct");
}

#[laravel::test]
async fn a_forged_request_renders_the_419_page_in_the_layout(app: Application) {
    app.post("/logout")
        .header("sec-fetch-site", "cross-site")
        .await
        .assert_status(419)
        .assert_see("419 · 518.codes")
        .assert_see("› code of conduct");
}

#[laravel::test]
async fn a_missing_storage_file_renders_the_404_page(app: Application) {
    app.get("/storage/meetup-images/no-such-photo.jpg")
        .await
        .assert_status(404)
        .assert_see("518.codes")
        .assert_see("› code of conduct");
}

#[laravel::test]
async fn stored_files_are_served_from_the_public_disk(app: Application) -> laravel::Result<()> {
    let disk = laravel::storage::fake("public")?;
    disk.put("meetup-images/photo.jpg", "jpeg bytes").await?;

    app.get("/storage/meetup-images/photo.jpg")
        .await
        .assert_ok()
        .assert_see("jpeg bytes");

    Ok(())
}
