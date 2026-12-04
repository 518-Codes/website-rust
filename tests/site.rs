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
