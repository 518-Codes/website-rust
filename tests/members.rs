//! The members directory, profiles, and the profile editor, ported from the PHP app's
//! tests/Feature/Members and tests/Feature/Notifications/EditProfilePreferencesTest.

use app::models::{Experience, NotificationPreferences, Project, Skill, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn member(username: &str) -> laravel::Result<User> {
    create!(User::factory() { username }).await
}

#[laravel::test]
async fn the_directory_lists_members_with_usernames(app: Application) -> laravel::Result<()> {
    let ada = member("ada").await?;
    let grace = member("grace").await?;

    app.get("/members")
        .await
        .assert_ok()
        .assert_see(&ada.name)
        .assert_see(&grace.name);

    Ok(())
}

#[laravel::test]
async fn the_directory_searches_by_name(app: Application) -> laravel::Result<()> {
    create!(User::factory() { name: "Ada Tang", username: "ada" }).await?;
    create!(User::factory() { name: "Bob Smith", username: "bob" }).await?;

    app.get("/members?search=Ada")
        .await
        .assert_ok()
        .assert_see("Ada Tang")
        .assert_dont_see("Bob Smith");

    Ok(())
}

#[laravel::test]
async fn a_profile_shows_the_member(app: Application) -> laravel::Result<()> {
    let ada = create!(User::factory() { username: "ada", headline: "Senior Engineer" }).await?;
    let skill = create!(Skill {
        name: "Laravel",
        slug: "laravel"
    })
    .await?;
    ada.skills().attach(&skill).await?;
    create!(ada.experiences() { title: "Lead Dev", company: "Acme", start_year: 2020u16 }).await?;
    create!(ada.projects() { title: "My App" }).await?;

    app.get("/members/ada")
        .await
        .assert_ok()
        .assert_see(&ada.name)
        .assert_see("Senior Engineer")
        .assert_see("Laravel")
        .assert_see("Lead Dev")
        .assert_see("Acme")
        .assert_see("2020 – present")
        .assert_see("My App");

    Ok(())
}

#[laravel::test]
async fn an_unknown_username_is_a_404(app: Application) {
    app.get("/members/nobody").await.assert_not_found();
}

#[laravel::test]
async fn only_the_owner_sees_the_edit_link(app: Application) -> laravel::Result<()> {
    let ada = member("ada").await?;
    let bob = member("bob").await?;

    app.get("/members/ada").acting_as(&ada).await.assert_see("edit profile");
    app.get("/members/ada")
        .acting_as(&bob)
        .await
        .assert_dont_see("edit profile");
    app.get("/members/ada").await.assert_dont_see("edit profile");

    Ok(())
}

#[laravel::test]
async fn the_editor_needs_a_login_and_the_owner(app: Application) -> laravel::Result<()> {
    let ada = member("ada").await?;
    let bob = member("bob").await?;

    app.get("/members/ada/edit").await.assert_redirect_to("/login");
    app.get("/members/ada/edit").acting_as(&bob).await.assert_forbidden();
    app.get("/members/ada/edit")
        .acting_as(&ada)
        .await
        .assert_ok()
        .assert_see("edit profile · ada");

    app.post("/members/ada")
        .acting_as(&bob)
        .form([("headline", "Hacked")])
        .await
        .assert_forbidden();
    assert_eq!(User::find_or_fail(ada.id).await?.headline, None);

    Ok(())
}

#[laravel::test]
async fn the_owner_updates_the_basics(app: Application) -> laravel::Result<()> {
    let ada = member("ada").await?;

    app.post("/members/ada")
        .acting_as(&ada)
        .form([
            ("headline", "Lead Engineer"),
            ("bio", "I build things."),
            ("company", "Acme Corp"),
            ("pref_rsvp_confirmation", "on"),
        ])
        .await
        .assert_redirect_to("/members/ada");

    let ada = User::find_or_fail(ada.id).await?;
    assert_eq!(ada.headline.as_deref(), Some("Lead Engineer"));
    assert_eq!(ada.bio.as_deref(), Some("I build things."));
    assert_eq!(ada.company.as_deref(), Some("Acme Corp"));
    assert_eq!(ada.github_url, None, "a blank field clears the column");

    Ok(())
}

#[laravel::test]
async fn social_urls_must_be_urls(app: Application) -> laravel::Result<()> {
    let ada = member("ada").await?;

    app.post("/members/ada")
        .acting_as(&ada)
        .from("/members/ada/edit")
        .form([("github_url", "not-a-url")])
        .await
        .assert_invalid_messages(&[("github_url", "valid URL")]);

    Ok(())
}

#[laravel::test]
async fn skills_are_attached_and_created_by_name(app: Application) -> laravel::Result<()> {
    let ada = member("ada").await?;
    let php = create!(Skill {
        name: "PHP",
        slug: "php"
    })
    .await?;

    app.post("/members/ada")
        .acting_as(&ada)
        .form([
            ("skill_ids[]", php.id.to_string().as_str()),
            ("new_skills[]", "Rust Lang"),
            ("pref_rsvp_confirmation", "on"),
        ])
        .await
        .assert_redirect_to("/members/ada");

    let rust = Skill::first_where(Skill::slug.eq("rust-lang"))
        .await?
        .expect("the new skill is created from its name");
    assert_eq!(rust.name, "Rust Lang");
    let mut ids: Vec<u64> = ada.skills().get().await?.iter().map(|skill| skill.id).collect();
    ids.sort();
    assert_eq!(ids, [php.id, rust.id]);

    Ok(())
}

#[laravel::test]
async fn experiences_and_projects_are_saved_and_removed(app: Application) -> laravel::Result<()> {
    let ada = member("ada").await?;
    let old = create!(ada.experiences() { title: "Old job", company: "Gone Inc", start_year: 2010u16 }).await?;
    let kept = create!(ada.experiences() { title: "Kept", company: "Acme", start_year: 2015u16 }).await?;
    let dropped = create!(ada.projects() { title: "Dropped" }).await?;

    app.post("/members/ada")
        .acting_as(&ada)
        .form([
            ("experiences[0][id]", kept.id.to_string().as_str()),
            ("experiences[0][title]", "Renamed"),
            ("experiences[0][company]", "Acme"),
            ("experiences[0][start_year]", "2015"),
            ("experiences[0][end_year]", "2018"),
            ("experiences[1][id]", ""),
            ("experiences[1][title]", "New job"),
            ("experiences[1][start_year]", "2019"),
            ("experiences[1][end_year]", ""),
            ("projects[0][id]", ""),
            ("projects[0][title]", "Fresh"),
            ("projects[0][url]", "https://example.com"),
        ])
        .await
        .assert_redirect_to("/members/ada");

    assert!(
        Experience::find(old.id).await?.is_none(),
        "an entry the form dropped is deleted"
    );
    let kept = Experience::find_or_fail(kept.id).await?;
    assert_eq!((kept.title.as_str(), kept.end_year), ("Renamed", Some(2018)));
    let titles: Vec<String> = ada.experiences().get().await?.into_iter().map(|e| e.title).collect();
    assert_eq!(titles.len(), 2);
    assert!(titles.contains(&"New job".to_owned()));
    assert!(Project::find(dropped.id).await?.is_none());
    assert_eq!(ada.projects().get().await?[0].title, "Fresh");

    Ok(())
}

#[laravel::test]
async fn experience_years_are_checked(app: Application) -> laravel::Result<()> {
    let ada = member("ada").await?;

    app.post("/members/ada")
        .acting_as(&ada)
        .from("/members/ada/edit")
        .form([
            ("experiences[0][title]", "Dev"),
            ("experiences[0][start_year]", "1900"),
            ("projects[0][title]", ""),
        ])
        .await
        .assert_invalid(&["experiences.0.start_year", "projects.0.title"]);

    Ok(())
}

#[laravel::test]
async fn the_editor_shows_stored_preferences(app: Application) -> laravel::Result<()> {
    let prefs = NotificationPreferences {
        rsvp_confirmation: true,
        announcements: false,
        reminders_enabled: true,
        reminder_timing: vec!["1h".into()],
    };
    let ada = create!(User::factory() { username: "ada", stored_notification_preferences: Some(prefs) }).await?;

    let page = app.get("/members/ada/edit").acting_as(&ada).await;
    page.assert_ok();
    let html = page.text();
    assert!(html.contains("name=\"pref_rsvp_confirmation\" checked"));
    assert!(!html.contains("name=\"pref_announcements\" checked"));
    assert!(html.contains("value=\"1h\" checked"));
    assert!(!html.contains("value=\"24h\" checked"));

    Ok(())
}

#[laravel::test]
async fn saving_writes_the_php_json_shape(app: Application) -> laravel::Result<()> {
    let ada = member("ada").await?;

    app.post("/members/ada")
        .acting_as(&ada)
        .form([
            ("pref_announcements", "on"),
            ("pref_reminders_enabled", "on"),
            ("pref_reminder_timing[]", "24h"),
        ])
        .await
        .assert_redirect_to("/members/ada");

    let ada = User::find_or_fail(ada.id).await?;
    assert_eq!(
        ada.notification_preferences(),
        NotificationPreferences {
            rsvp_confirmation: false,
            announcements: true,
            reminders_enabled: true,
            reminder_timing: vec!["24h".into()],
        }
    );
    assert_eq!(
        serde_json::to_value(ada.stored_notification_preferences.unwrap())?,
        json!({"rsvp_confirmation": false, "announcements": true, "reminders_enabled": true, "reminder_timing": ["24h"]})
    );

    Ok(())
}

#[laravel::test]
async fn reminders_need_a_timing_when_enabled(app: Application) -> laravel::Result<()> {
    let ada = member("ada").await?;

    app.post("/members/ada")
        .acting_as(&ada)
        .from("/members/ada/edit")
        .form([("pref_reminders_enabled", "on")])
        .await
        .assert_invalid(&["pref_reminder_timing"]);

    app.post("/members/ada")
        .acting_as(&ada)
        .form([("headline", "Fine")])
        .await
        .assert_redirect_to("/members/ada");

    Ok(())
}

#[laravel::test]
async fn an_avatar_is_stored_on_the_public_disk(app: Application) -> laravel::Result<()> {
    use laravel::http::client::Attachment;

    let disk = laravel::storage::fake("public")?;
    let ada = member("ada").await?;

    app.post("/members/ada")
        .acting_as(&ada)
        .attach("avatar", Attachment::from_path("tests/fixtures/avatar.png"))
        .await
        .assert_redirect_to("/members/ada");

    let path = User::find_or_fail(ada.id)
        .await?
        .avatar_path
        .expect("the upload's path is saved");
    assert!(path.starts_with("avatars/") && path.ends_with(".png"), "{path}");
    disk.assert_exists(&path).await;

    app.get("/members/ada").await.assert_see(&format!("/storage/{path}"));

    Ok(())
}

#[laravel::test]
async fn members_issue_and_revoke_api_tokens(app: Application) -> laravel::Result<()> {
    let ada = member("ada").await?;
    let bob = member("bob").await?;

    let login = app
        .post("/login")
        .form([("email", ada.email.as_str()), ("password", "password")])
        .await;
    let created = app
        .post("/members/ada/tokens")
        .with_cookies_from(&login)
        .form([("name", "discord-bot")])
        .await;
    created.assert_redirect_to("/members/ada/edit");
    let page = app.get("/members/ada/edit").with_cookies_from(&created).await;
    page.assert_ok();
    let html = page.text();
    let bearer = html
        .split("readonly value=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the token is shown once");
    let token = app::models::PersonalAccessToken::find_by_bearer(bearer)
        .await?
        .expect("the bearer resolves");
    assert_eq!((token.name.as_str(), token.tokenable_id), ("discord-bot", ada.id));
    let (id, plain) = bearer.split_once('|').unwrap();
    assert_eq!(id, token.id.to_string());
    assert_eq!(plain.len(), 48, "40 characters and the CRC32B");

    app.post(format!("/members/ada/tokens/{}/delete", token.id))
        .acting_as(&bob)
        .await
        .assert_forbidden();
    assert!(app::models::PersonalAccessToken::find(token.id).await?.is_some());

    app.post(format!("/members/ada/tokens/{}/delete", token.id))
        .acting_as(&ada)
        .await
        .assert_redirect_to("/members/ada/edit");
    assert!(app::models::PersonalAccessToken::find(token.id).await?.is_none());

    Ok(())
}
