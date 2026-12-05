//! Verifying a member's email, which posting and commenting need.

use app::mail::VerifyEmail;
use app::models::User;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

/// The path and query of the link in the last verification email queued for `email`.
fn link(mail: &mail::MailFake, email: &str) -> String {
    let url = mail
        .queued::<VerifyEmail>()
        .into_iter()
        .rev()
        .find(|sent| sent.has_to(email))
        .map(|sent| sent.mailable().url.clone())
        .expect("a verification email");
    let start = url.find("/verify-email/").expect("the verification path");
    url[start..].to_owned()
}

#[laravel::test]
async fn registering_sends_a_link_that_verifies_the_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    app.post("/register")
        .form([
            ("name", "Ada Tang"),
            ("username", "adatang"),
            ("email", "ada@example.com"),
            ("password", "password123"),
            ("password_confirmation", "password123"),
        ])
        .await
        .assert_redirect();
    let user = User::first_where(User::username.eq("adatang")).await?.unwrap();
    assert!(!user.has_verified_email());

    let path = link(&mail, "ada@example.com");
    app.get(&path).acting_as(&user).await.assert_redirect();
    assert!(User::find_or_fail(user.id).await?.has_verified_email());

    Ok(())
}

#[laravel::test]
async fn a_tampered_or_foreign_link_does_not_verify(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let ada = create!(User::factory().unverified() { email: "ada@example.com" }).await?;
    let other = User::factory().unverified().create().await?;

    app.post("/verify-email").acting_as(&ada).await.assert_redirect();
    let path = link(&mail, "ada@example.com");

    app.get(path.replace("signature=", "signature=x"))
        .acting_as(&ada)
        .await
        .assert_forbidden();
    app.get(&path).acting_as(&other).await.assert_forbidden();
    assert!(!User::find_or_fail(ada.id).await?.has_verified_email());
    assert!(!User::find_or_fail(other.id).await?.has_verified_email());

    Ok(())
}

#[laravel::test]
async fn the_notice_sends_unverified_members_back_where_they_were_going(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let ada = create!(User::factory().unverified() { email: "ada@example.com" }).await?;

    app.get("/posts/new")
        .acting_as(&ada)
        .await
        .assert_redirect_to("/verify-email")
        .assert_session_has("url.intended", laravel::url::to("/posts/new"));
    app.get("/verify-email")
        .acting_as(&ada)
        .await
        .assert_ok()
        .assert_see("ada@example.com");

    app.post("/verify-email").acting_as(&ada).await.assert_redirect();
    let path = link(&mail, "ada@example.com");
    app.get(&path)
        .acting_as(&ada)
        .with_session(json!({ "url": { "intended": laravel::url::to("/posts/new") } }))
        .await
        .assert_redirect_to("/posts/new");

    Ok(())
}

#[laravel::test]
async fn admins_mark_an_email_verified(app: Application) -> laravel::Result<()> {
    let member = User::factory().unverified().create().await?;
    let admin = User::factory().admin().create().await?;

    app.put(format!("/admin/users/{}", member.id))
        .acting_as(&admin)
        .form([
            ("name", member.name.as_str()),
            ("email", member.email.as_str()),
            ("email_verified", "1"),
        ])
        .await
        .assert_redirect();
    assert!(User::find_or_fail(member.id).await?.has_verified_email());

    Ok(())
}
