//! The site-wide terminal's `POST /terminal`, which replaces the PHP app's Livewire component.
//! Each step posts the line typed and the progress the last reply returned.

use app::models::{Meetup, MeetupStatus, Rsvp, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

/// The reply's lines as `type|text`, so a test reads like the terminal's screen.
fn screen(reply: &Value) -> Vec<String> {
    reply["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| format!("{}|{}", line["type"].as_str().unwrap(), line["text"].as_str().unwrap()))
        .collect()
}

async fn type_line(app: &Application, input: &str, progress: &Value) -> Value {
    let response = app
        .post("/terminal")
        .json(json!({ "input": input, "progress": progress }))
        .await;
    response.assert_ok();
    response.json()
}

async fn meetup(slug: &str, status: MeetupStatus) -> laravel::Result<Meetup> {
    create!(Meetup::factory() { slug, title: "Build Night", status }).await
}

#[laravel::test]
async fn help_lists_every_command(app: Application) {
    let reply = type_line(&app, "help", &json!({})).await;
    let screen = screen(&reply);

    assert_eq!(screen[0], "input|$ help");
    assert_eq!(screen[1], "output|available commands:");
    assert_eq!(screen.len(), 12);
}

#[laravel::test]
async fn commands_are_case_insensitive_and_unknown_ones_are_errors(app: Application) {
    assert_eq!(
        screen(&type_line(&app, "HELP", &json!({})).await)[1],
        "output|available commands:"
    );
    assert_eq!(
        screen(&type_line(&app, "nope", &json!({})).await)[1],
        "error|Unknown command: nope. Type `help` for available commands."
    );
}

#[laravel::test]
async fn clear_resets_the_screen_to_the_greeting(app: Application) {
    let reply = type_line(&app, "clear", &json!({})).await;

    assert_eq!(reply["clear"], true);
    assert_eq!(
        screen(&reply),
        ["system|518.codes terminal v1.0.0 — type `help` to get started"]
    );
}

#[laravel::test]
async fn events_lists_published_upcoming_meetups_only(app: Application) -> laravel::Result<()> {
    meetup("shown", MeetupStatus::Published).await?;
    meetup("hidden-draft", MeetupStatus::Draft).await?;

    let screen = screen(&type_line(&app, "events", &json!({})).await);

    assert!(screen[1].starts_with("output|EVENT"));
    assert!(screen.iter().any(|line| line.ends_with(" shown")));
    assert!(!screen.iter().any(|line| line.contains("hidden-draft")));
    assert_eq!(screen.last().unwrap(), "dim|1 event(s) · rsvp <slug> to register");

    Ok(())
}

#[laravel::test]
async fn host_and_whois_for_a_guest(app: Application) {
    let host = screen(&type_line(&app, "host", &json!({})).await);
    assert!(host[1].contains("propose an event") && host.last().unwrap().ends_with("/host"));

    let whois = screen(&type_line(&app, "whois", &json!({})).await);
    assert_eq!(whois[1], "accent|518.codes");
    assert_eq!(
        whois.last().unwrap(),
        "dim|Albany · Troy · Schenectady · Saratoga Springs"
    );
}

#[laravel::test]
async fn whois_describes_the_logged_in_member(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { username: "ada", headline: "Engineer" }).await?;

    let reply = app
        .post("/terminal")
        .acting_as(&user)
        .json(json!({ "input": "whois" }))
        .await;
    let screen = screen(&reply.json());

    assert_eq!(screen[1], "accent|ada");
    assert!(screen.contains(&"output|headline  Engineer".to_owned()));
    assert_eq!(screen.last().unwrap(), "dim|events attended: 0 · profile: /members/ada");

    Ok(())
}

#[laravel::test]
async fn directions_link_to_google_maps(app: Application) -> laravel::Result<()> {
    meetup("build-night", MeetupStatus::Published).await?;

    let directions = screen(&type_line(&app, "directions build-night", &json!({})).await);

    assert!(
        directions
            .iter()
            .any(|line| line.starts_with("link|https://www.google.com/maps/dir/?api=1&destination=The+Hollow+Bar+"))
    );
    assert_eq!(
        screen(&type_line(&app, "directions", &json!({})).await)[1],
        "error|Usage: directions <event-slug>  (run `events` to see slugs)"
    );
    assert_eq!(
        screen(&type_line(&app, "directions missing", &json!({})).await)[1],
        "error|No published event found with slug \"missing\"."
    );

    Ok(())
}

#[laravel::test]
async fn a_guest_rsvps_by_name_and_email_and_a_repeat_is_refused(app: Application) -> laravel::Result<()> {
    let meetup = meetup("build-night", MeetupStatus::Published).await?;
    let member = create!(User::factory() { email: "Grace@Example.com" }).await?;

    let reply = type_line(&app, "rsvp build-night", &json!({})).await;
    assert_eq!(reply["progress"]["step"], "rsvp-name");
    assert_eq!(screen(&reply).last().unwrap(), "prompt|enter your name:");

    let reply = type_line(&app, "Grace", &reply["progress"]).await;
    assert_eq!(reply["progress"]["step"], "rsvp-email");

    let bad = type_line(&app, "not-an-email", &reply["progress"]).await;
    assert_eq!(
        screen(&bad)[1],
        "error|That doesn't look like a valid email. Try again:"
    );
    assert_eq!(bad["progress"]["step"], "rsvp-email");

    let done = type_line(&app, "Grace@Example.com", &reply["progress"]).await;
    assert_eq!(
        screen(&done)[1],
        "success|✓ You're going to \"Build Night\"! See you there."
    );
    assert_eq!(done["progress"]["step"], Value::Null);

    let rsvp = Rsvp::first_where(Rsvp::meetup_id.eq(meetup.id)).await?.unwrap();
    assert_eq!(
        (rsvp.name.as_str(), rsvp.user_id),
        ("Grace", Some(member.id)),
        "the email links to its member"
    );

    let again = type_line(
        &app,
        "Grace@Example.com",
        &json!({ "step": "rsvp-email", "slug": "build-night", "name": "Grace" }),
    )
    .await;
    assert_eq!(
        screen(&again)[1],
        "error|That email is already registered for this event."
    );

    Ok(())
}

#[laravel::test]
async fn a_member_rsvps_in_one_step(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let meetup = meetup("build-night", MeetupStatus::Published).await?;

    for expected in [
        "success|✓ You're going to \"Build Night\"! See you there.",
        "error|You're already registered for this event.",
    ] {
        let reply = app
            .post("/terminal")
            .acting_as(&user)
            .json(json!({ "input": "rsvp build-night" }))
            .await;
        assert_eq!(screen(&reply.json()).last().unwrap(), expected);
    }
    assert_eq!(Rsvp::query().filter(Rsvp::meetup_id.eq(meetup.id)).count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_forged_progress_cannot_rsvp_to_an_unpublished_meetup(app: Application) -> laravel::Result<()> {
    meetup("secret", MeetupStatus::Draft).await?;

    let reply = type_line(
        &app,
        "a@example.com",
        &json!({ "step": "rsvp-email", "slug": "secret", "name": "A" }),
    )
    .await;

    assert_eq!(screen(&reply)[1], "error|Event not found or no longer published.");
    assert_eq!(Rsvp::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn login_masks_the_password_and_logs_in(app: Application) -> laravel::Result<()> {
    create!(User::factory() { username: "ada", email: "ada@example.com" }).await?;

    let reply = type_line(&app, "login", &json!({})).await;
    assert_eq!(reply["progress"]["step"], "login-email");
    let reply = type_line(&app, "ada@example.com", &reply["progress"]).await;
    assert_eq!(reply["progress"]["step"], "login-password");

    let wrong = type_line(&app, "wrong", &reply["progress"]).await;
    assert_eq!(screen(&wrong), ["input|$ •••••", "error|Invalid email or password."]);
    assert_eq!(wrong["progress"]["step"], Value::Null);

    let response = app
        .post("/terminal")
        .json(json!({ "input": "password", "progress": reply["progress"] }))
        .await;
    response.assert_authenticated();
    let right: Value = response.json();
    assert_eq!(
        screen(&right),
        [
            "input|$ ••••••••",
            "success|✓ Logged in as ada. Welcome back.",
            "dim|redirecting to profile..."
        ]
    );
    assert_eq!(right["redirect_to"], "/members/ada");

    Ok(())
}

#[laravel::test]
async fn login_and_register_refuse_a_logged_in_member_and_logout_needs_one(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { username: "ada" }).await?;

    let as_member = |input: &'static str| app.post("/terminal").acting_as(&user).json(json!({ "input": input }));
    assert_eq!(
        screen(&as_member("login").await.json())[1],
        "error|You are already logged in as ada. Run `logout` first."
    );
    assert_eq!(
        screen(&as_member("register").await.json())[1],
        "error|You are already logged in as ada."
    );
    assert_eq!(
        screen(&as_member("logout").await.json())[1],
        "success|✓ Logged out. See you next time, ada."
    );

    assert_eq!(
        screen(&type_line(&app, "logout", &json!({})).await)[1],
        "error|You are not logged in."
    );

    Ok(())
}

#[laravel::test]
async fn register_walks_through_each_prompt(app: Application) -> laravel::Result<()> {
    create!(User::factory() { username: "taken", email: "taken@example.com" }).await?;

    let reply = type_line(&app, "register", &json!({})).await;
    assert_eq!(reply["progress"]["step"], "register-name");

    let short = type_line(&app, "A", &reply["progress"]).await;
    assert_eq!(screen(&short)[1], "error|Name must be at least 2 characters:");

    let reply = type_line(&app, "Ada Tang", &reply["progress"]).await;
    assert_eq!(screen(&reply)[1], "prompt|choose a username (suggested: ada-tang):");

    let taken = type_line(&app, "taken", &reply["progress"]).await;
    assert_eq!(screen(&taken)[1], "error|Username \"taken\" is taken. Try another:");

    let reply = type_line(&app, "Ada Tang", &reply["progress"]).await;
    assert_eq!(
        reply["progress"]["username"], "ada-tang",
        "a username is slugged like the PHP terminal does"
    );
    assert_eq!(reply["progress"]["step"], "register-email");

    let dupe = type_line(&app, "taken@example.com", &reply["progress"]).await;
    assert_eq!(
        screen(&dupe)[1],
        "error|That email is already registered. Try `login` instead."
    );
    assert_eq!(dupe["progress"]["step"], Value::Null);

    let reply = type_line(&app, "Ada@Example.com", &reply["progress"]).await;
    assert_eq!(screen(&reply)[1], "prompt|password (min 8 chars):");

    let weak = type_line(&app, "short", &reply["progress"]).await;
    assert_eq!(screen(&weak)[1], "error|Password must be at least 8 characters:");

    let response = app
        .post("/terminal")
        .json(json!({ "input": "password123", "progress": reply["progress"] }))
        .await;
    response.assert_authenticated();
    let done: Value = response.json();
    assert_eq!(done["redirect_to"], "/members/ada-tang/edit");

    let user = User::first_where(User::username.eq("ada-tang")).await?.unwrap();
    assert_eq!(user.email, "Ada@Example.com", "the email keeps its case");
    assert!(user.password.as_str().starts_with("$2y$"));

    Ok(())
}
