//! Logging in, registering, and logging out, ported from the PHP app's tests/Feature/Auth.

use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_login_and_register_pages_load(app: Application) {
    app.get("/login").await.assert_ok().assert_see("in the terminal below");
    app.get("/register")
        .await
        .assert_ok()
        .assert_see("in the terminal below");
}

#[laravel::test]
async fn a_member_logs_in_with_valid_credentials(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "ada@example.com" }).await?;

    app.post("/login")
        .form([("email", "ada@example.com"), ("password", "password")])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn login_keeps_the_case_of_the_email_the_way_php_does(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "Mixed.Case@Example.com" }).await?;

    app.post("/login")
        .form([("email", "Mixed.Case@Example.com"), ("password", "password")])
        .await
        .assert_authenticated();

    app.post("/login")
        .form([("email", "mixed.case@example.com"), ("password", "password")])
        .await
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn login_fails_with_the_wrong_password(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "ada@example.com" }).await?;

    app.post("/login")
        .from("/login")
        .form([("email", "ada@example.com"), ("password", "wrong")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn login_requires_an_email_and_a_password(app: Application) {
    app.post("/login")
        .from("/login")
        .form([("email", ""), ("password", "")])
        .await
        .assert_invalid_messages(&[("email", "required"), ("password", "required")]);
}

#[laravel::test]
async fn login_sends_a_member_back_to_the_page_they_wanted(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let guest = app
        .get(format!("/members/{}/edit", user.username.as_deref().unwrap()))
        .await;
    guest.assert_redirect_to("/login");

    app.post("/login")
        .with_cookies_from(&guest)
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_contains("/edit");

    Ok(())
}

#[laravel::test]
async fn a_logged_in_member_is_sent_away_from_login(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/login").acting_as(&user).await.assert_redirect_to("/");

    Ok(())
}

#[laravel::test]
async fn logging_out_ends_the_session(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/logout").acting_as(&user).await.assert_redirect_to("/");
    app.post("/logout").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn a_visitor_registers_and_lands_on_their_profile_editor(app: Application) -> laravel::Result<()> {
    app.post("/register")
        .form([
            ("name", "Ada Tang"),
            ("username", "adatang"),
            ("email", "Ada@Example.com"),
            ("password", "password123"),
            ("password_confirmation", "password123"),
        ])
        .await
        .assert_redirect_to("/members/adatang/edit")
        .assert_authenticated();

    let user = User::first_where(User::username.eq("adatang")).await?.unwrap();
    assert_eq!(
        user.email, "Ada@Example.com",
        "the email keeps the case it was typed in"
    );
    assert!(!user.is_admin);
    assert!(
        user.password.as_str().starts_with("$2y$"),
        "bcrypt, as the PHP app verifies"
    );
    assert!(laravel::hash::check("password123", &user.password).await);

    Ok(())
}

#[laravel::test]
async fn registering_needs_every_field(app: Application) {
    app.post("/register")
        .from("/register")
        .form([("name", ""), ("username", ""), ("email", ""), ("password", "")])
        .await
        .assert_invalid_messages(&[
            ("name", "required"),
            ("username", "required"),
            ("email", "required"),
            ("password", "required"),
        ]);
}

#[laravel::test]
async fn registering_needs_a_unique_username_and_email(app: Application) -> laravel::Result<()> {
    create!(User::factory() { username: "taken", email: "dupe@example.com" }).await?;

    app.post("/register")
        .from("/register")
        .form([
            ("name", "Other Person"),
            ("username", "taken"),
            ("email", "other@example.com"),
            ("password", "password123"),
            ("password_confirmation", "password123"),
        ])
        .await
        .assert_invalid(&["username"]);

    app.post("/register")
        .from("/register")
        .form([
            ("name", "Other Person"),
            ("username", "otherperson"),
            ("email", "dupe@example.com"),
            ("password", "password123"),
            ("password_confirmation", "password123"),
        ])
        .await
        .assert_invalid(&["email"]);

    Ok(())
}

#[laravel::test]
async fn registering_checks_the_username_characters_and_the_password(app: Application) {
    app.post("/register")
        .from("/register")
        .form([
            ("name", "Ada"),
            ("username", "not valid!"),
            ("email", "ada@example.com"),
            ("password", "short"),
            ("password_confirmation", "short"),
        ])
        .await
        .assert_invalid(&["username", "password"]);

    app.post("/register")
        .from("/register")
        .form([
            ("name", "Ada"),
            ("username", "ada"),
            ("email", "ada@example.com"),
            ("password", "password123"),
            ("password_confirmation", "wrong"),
        ])
        .await
        .assert_invalid(&["password"]);
}
