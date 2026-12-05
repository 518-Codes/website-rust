//! The site-wide terminal. The PHP app's Livewire `Terminal` component keeps its prompt state on
//! the server for as long as the page lives; here the page posts each line it types, together with
//! the state it got back last time, and renders the lines that come back. Every step checks its
//! input again, so a hand-made state can't skip a prompt.

use laravel::auth::Auth;
use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::Validate;
use serde::{Deserialize, Serialize};

use crate::http::handlers::email_verifications;
use crate::models::{Meetup, MeetupStatus, Rsvp, User};

const GREETING: &str = "518.codes terminal v1.0.0 — type `help` to get started";

#[laravel::input]
#[validate(anyone)]
pub struct Submission {
    input: Option<String>,
    #[serde(default)]
    progress: Progress,
}

/// What the terminal is waiting for, and what it has collected so far. The PHP component's
/// `rsvpState` and its `rsvpSlug`, `rsvpName`, `loginEmail`, and `register*` properties.
#[laravel::input]
#[derive(Default, Serialize)]
pub struct Progress {
    step: Option<Step>,
    slug: Option<String>,
    name: Option<String>,
    email: Option<String>,
    username: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    RsvpName,
    RsvpEmail,
    LoginEmail,
    LoginPassword,
    RegisterName,
    RegisterUsername,
    RegisterEmail,
    RegisterPassword,
}

#[derive(Serialize)]
struct Line {
    r#type: &'static str,
    text: String,
}

#[derive(Serialize)]
pub struct Reply {
    lines: Vec<Line>,
    progress: Progress,
    clear: bool,
    redirect_to: Option<String>,
    csrf: String,
}

pub async fn store(auth: Auth<User>, Valid(submission): Valid<Submission>) -> laravel::Result<Json<Reply>> {
    let mut terminal = Terminal {
        auth,
        lines: Vec::new(),
        progress: submission.progress,
        clear: false,
        redirect_to: None,
    };

    let raw = submission.input.as_deref().unwrap_or_default().trim();
    if !raw.is_empty() {
        terminal.submit(raw).await?;
    }

    Ok(Json(Reply {
        lines: terminal.lines,
        progress: terminal.progress,
        clear: terminal.clear,
        redirect_to: terminal.redirect_to,
        csrf: laravel::session::csrf_token()?,
    }))
}

struct Terminal {
    auth: Auth<User>,
    lines: Vec<Line>,
    progress: Progress,
    clear: bool,
    redirect_to: Option<String>,
}

impl Terminal {
    fn say(&mut self, kind: &'static str, text: impl Into<String>) {
        self.lines.push(Line {
            r#type: kind,
            text: text.into(),
        });
    }

    async fn submit(&mut self, raw: &str) -> laravel::Result<()> {
        let is_password = matches!(self.progress.step, Some(Step::LoginPassword | Step::RegisterPassword));
        let shown = if is_password {
            "•".repeat(raw.len())
        } else {
            raw.to_owned()
        };
        self.say("input", format!("$ {shown}"));

        match self.progress.step {
            Some(Step::RsvpName) => self.rsvp_name(raw),
            Some(Step::RsvpEmail) => self.rsvp_email(raw).await?,
            Some(Step::LoginEmail) => self.login_email(raw).await,
            Some(Step::LoginPassword) => self.login_password(raw).await?,
            Some(Step::RegisterName) => self.register_name(raw),
            Some(Step::RegisterUsername) => self.register_username(raw).await?,
            Some(Step::RegisterEmail) => self.register_email(raw).await?,
            Some(Step::RegisterPassword) => self.register_password(raw).await?,
            None => self.command(raw).await?,
        }

        Ok(())
    }

    async fn command(&mut self, raw: &str) -> laravel::Result<()> {
        let (command, args) = match raw.split_once(char::is_whitespace) {
            Some((command, args)) => (command, args.trim_start()),
            None => (raw, ""),
        };

        match command.to_lowercase().as_str() {
            "help" => self.help(),
            "events" => self.events().await?,
            "directions" => self.directions(args).await?,
            "host" => self.host(),
            "whois" => self.whois().await?,
            "rsvp" => self.rsvp(args).await?,
            "login" => self.login().await?,
            "logout" => self.logout().await?,
            "register" => self.register().await?,
            "clear" => self.clear(),
            other => self.say(
                "error",
                format!("Unknown command: {other}. Type `help` for available commands."),
            ),
        }

        Ok(())
    }

    fn help(&mut self) {
        for line in [
            "available commands:",
            "  help              show this message",
            "  events            list upcoming events",
            "  directions <slug> get directions to an event",
            "  host              propose an event",
            "  rsvp <slug>       RSVP to an event",
            "  whois             about 518.codes (or yourself)",
            "  login             log in to your account",
            "  register          create a new account",
            "  logout            log out",
            "  clear             clear the terminal",
        ] {
            self.say("output", line);
        }
    }

    async fn events(&mut self) -> laravel::Result<()> {
        let meetups = Meetup::query()
            .filter(Meetup::is_published() & Meetup::is_upcoming())
            .order_by(Meetup::starts_at)
            .get()
            .await?;

        if meetups.is_empty() {
            self.say("output", "// no upcoming events scheduled");
            self.say("dim", "want to host one? visit 518.codes/#host");

            return Ok(());
        }

        self.say("output", format!("{:<32} {:<20} {}", "EVENT", "DATE", "SLUG"));
        self.say("dim", "─".repeat(72));

        for meetup in &meetups {
            self.say(
                "output",
                format!(
                    "{:<32} {:<20} {}",
                    shorten(&meetup.title, 30),
                    meetup.starts_at.0.strftime("%b %-d, %Y %-I:%M %P"),
                    meetup.slug
                ),
            );
        }

        self.say("dim", format!("{} event(s) · rsvp <slug> to register", meetups.len()));

        Ok(())
    }

    fn host(&mut self) {
        self.say("output", "// propose an event");
        self.say("output", "   Got a topic, a venue, or just a Tuesday?");
        self.say(
            "output",
            "   Submit a one-paragraph proposal and we'll handle the rest.",
        );
        self.say("dim", "─".repeat(72));
        self.say("link", laravel::url::to("/host"));
    }

    async fn whois(&mut self) -> laravel::Result<()> {
        let Some(mut user) = self.auth.user().await? else {
            self.say("accent", "518.codes");
            self.say("output", "");
            self.say("output", "Developers in New York's Capital Region.");
            self.say("output", "");
            self.say("output", "Happy hour every Wednesday, build night once a month.");
            self.say("output", "Free, and open to anyone who's into code.");
            self.say("output", "");
            self.say("dim", crate::app::CITIES.join(" · "));

            return Ok(());
        };

        let rsvps = user.rsvps().count().await?;
        user.load(User::skills).await?;
        let skills = user
            .skills
            .iter()
            .map(|skill| skill.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let username = user.username.clone().unwrap_or_default();

        self.say("accent", username.clone());
        self.say("output", "");
        self.say("output", format!("name      {}", user.name));
        self.say("output", format!("email     {}", user.email));
        for (label, value) in [("headline", &user.headline), ("company ", &user.company)] {
            if let Some(value) = value.as_deref().filter(|value| !value.is_empty() && *value != "0") {
                self.say("output", format!("{label}  {value}"));
            }
        }
        if !skills.is_empty() {
            self.say("output", format!("skills    {skills}"));
        }
        self.say("output", "");
        self.say(
            "dim",
            format!("events attended: {rsvps} · profile: /members/{username}"),
        );

        Ok(())
    }

    async fn directions(&mut self, slug: &str) -> laravel::Result<()> {
        if slug.is_empty() {
            self.say("error", "Usage: directions <event-slug>  (run `events` to see slugs)");

            return Ok(());
        }

        let Some(meetup) = published_meetup(slug).await? else {
            self.not_found(slug);

            return Ok(());
        };

        let maps = format!(
            "https://www.google.com/maps/dir/?api=1&destination={}",
            urlencoding(&meetup.location)
        );

        self.say("output", format!("// directions to: {}", meetup.title));
        self.say("output", format!("   {}", meetup.location));
        self.say(
            "output",
            format!("   {}", meetup.starts_at.0.strftime("%a, %b %-d, %Y · %-I:%M %P")),
        );
        self.say("dim", "─".repeat(72));
        self.say("link", maps);
        self.say("dim", "↑ open in browser for turn-by-turn directions");

        Ok(())
    }

    fn not_found(&mut self, slug: &str) {
        self.say("error", format!("No published event found with slug \"{slug}\"."));
        self.say("dim", "Run `events` to see available slugs.");
    }

    async fn rsvp(&mut self, slug: &str) -> laravel::Result<()> {
        if slug.is_empty() {
            self.say("error", "Usage: rsvp <event-slug>  (run `events` to see slugs)");

            return Ok(());
        }

        let Some(meetup) = published_meetup(slug).await? else {
            self.not_found(slug);

            return Ok(());
        };

        self.progress.slug = Some(slug.to_owned());
        self.say("output", format!("RSVPing to: {}", meetup.title));
        self.say(
            "output",
            format!(
                "{} · {}",
                meetup.starts_at.0.strftime("%a, %b %-d, %Y · %-I:%M %P"),
                meetup.location
            ),
        );

        if let Some(user) = self.auth.user().await? {
            match record_rsvp(&meetup, &user.name, &user.email, Some(user.id)).await? {
                true => self.say(
                    "success",
                    format!("✓ You're going to \"{}\"! See you there.", meetup.title),
                ),
                false => self.say("error", "You're already registered for this event."),
            }

            return Ok(());
        }

        self.progress.step = Some(Step::RsvpName);
        self.say("prompt", "enter your name:");

        Ok(())
    }

    fn rsvp_name(&mut self, raw: &str) {
        self.progress.name = Some(raw.to_owned());
        self.progress.step = Some(Step::RsvpEmail);
        self.say("prompt", "enter your email:");
    }

    async fn rsvp_email(&mut self, raw: &str) -> laravel::Result<()> {
        if !is_email(raw).await {
            self.say("error", "That doesn't look like a valid email. Try again:");
            self.say("prompt", "enter your email:");

            return Ok(());
        }

        let slug = self.progress.slug.clone().unwrap_or_default();
        let Some(meetup) = published_meetup(&slug).await? else {
            self.say("error", "Event not found or no longer published.");
            self.reset_rsvp();

            return Ok(());
        };

        let existing = User::first_where(User::email.eq(raw)).await?;
        let name = self.progress.name.clone().unwrap_or_default();

        match record_rsvp(&meetup, &name, raw, existing.map(|user| user.id)).await? {
            true => self.say(
                "success",
                format!("✓ You're going to \"{}\"! See you there.", meetup.title),
            ),
            false => self.say("error", "That email is already registered for this event."),
        }
        self.reset_rsvp();

        Ok(())
    }

    fn reset_rsvp(&mut self) {
        self.progress = Progress::default();
    }

    async fn login(&mut self) -> laravel::Result<()> {
        if let Some(user) = self.auth.user().await? {
            let username = user.username.unwrap_or_default();
            self.say(
                "error",
                format!("You are already logged in as {username}. Run `logout` first."),
            );

            return Ok(());
        }

        self.progress.step = Some(Step::LoginEmail);
        self.say("output", "// login to 518.codes");
        self.say("prompt", "email:");

        Ok(())
    }

    async fn login_email(&mut self, raw: &str) {
        if !is_email(raw).await {
            self.say("error", "Enter a valid email address:");
            self.say("prompt", "email:");

            return;
        }

        self.progress.email = Some(raw.to_owned());
        self.progress.step = Some(Step::LoginPassword);
        self.say("prompt", "password:");
    }

    async fn login_password(&mut self, raw: &str) -> laravel::Result<()> {
        let email = self.progress.email.take().unwrap_or_default();
        let password = laravel::hash::Password::from(raw);

        match self.auth.validate(&email, &password).await? {
            Some(user) => {
                let username = user.username.clone().unwrap_or_default();
                self.auth.login(&user).await?;
                self.say("success", format!("✓ Logged in as {username}. Welcome back."));
                self.say("dim", "redirecting to profile...");
                self.redirect_to = Some(format!("/members/{username}"));
            }
            None => self.say("error", "Invalid email or password."),
        }
        self.progress.step = None;

        Ok(())
    }

    async fn logout(&mut self) -> laravel::Result<()> {
        let Some(user) = self.auth.user().await? else {
            self.say("error", "You are not logged in.");

            return Ok(());
        };

        self.auth.logout().await?;
        self.say(
            "success",
            format!(
                "✓ Logged out. See you next time, {}.",
                user.username.unwrap_or_default()
            ),
        );

        Ok(())
    }

    async fn register(&mut self) -> laravel::Result<()> {
        if let Some(user) = self.auth.user().await? {
            self.say(
                "error",
                format!("You are already logged in as {}.", user.username.unwrap_or_default()),
            );

            return Ok(());
        }

        self.progress.step = Some(Step::RegisterName);
        self.say("output", "// create a 518.codes account");
        self.say("prompt", "your name:");

        Ok(())
    }

    fn register_name(&mut self, raw: &str) {
        if raw.len() < 2 {
            self.say("error", "Name must be at least 2 characters:");
            self.say("prompt", "your name:");

            return;
        }

        let suggestion = raw.ascii().slug();
        self.progress.name = Some(raw.to_owned());
        self.progress.username = Some(suggestion.clone());
        self.progress.step = Some(Step::RegisterUsername);
        self.say("prompt", format!("choose a username (suggested: {suggestion}):"));
    }

    async fn register_username(&mut self, raw: &str) -> laravel::Result<()> {
        let username = raw.ascii().slug();
        if username.len() < 2 {
            self.say("error", "Username must be at least 2 characters:");
            self.say("prompt", "choose a username:");

            return Ok(());
        }
        if User::query().filter(User::username.eq(&username)).exists().await? {
            self.say("error", format!("Username \"{username}\" is taken. Try another:"));
            self.say("prompt", "choose a username:");

            return Ok(());
        }

        self.progress.username = Some(username);
        self.progress.step = Some(Step::RegisterEmail);
        self.say("prompt", "email:");

        Ok(())
    }

    async fn register_email(&mut self, raw: &str) -> laravel::Result<()> {
        if !is_email(raw).await {
            self.say("error", "Enter a valid email address:");
            self.say("prompt", "email:");

            return Ok(());
        }
        if User::query().filter(User::email.eq(raw)).exists().await? {
            self.say("error", "That email is already registered. Try `login` instead.");
            self.progress = Progress::default();

            return Ok(());
        }

        self.progress.email = Some(raw.to_owned());
        self.progress.step = Some(Step::RegisterPassword);
        self.say("prompt", "password (min 8 chars):");

        Ok(())
    }

    async fn register_password(&mut self, raw: &str) -> laravel::Result<()> {
        if raw.len() < 8 {
            self.say("error", "Password must be at least 8 characters:");
            self.say("prompt", "password:");

            return Ok(());
        }

        let name = self.progress.name.clone().unwrap_or_default();
        let username = self.progress.username.clone().unwrap_or_default();
        let email = self.progress.email.clone().unwrap_or_default();

        let taken = User::query()
            .filter(User::email.eq(&email) | User::username.eq(&username))
            .exists()
            .await?;
        if name.len() < 2 || username.len() < 2 || !is_email(&email).await || taken {
            self.say(
                "error",
                "That name, username, or email isn't available. Try `register` again.",
            );
            self.progress = Progress::default();

            return Ok(());
        }

        let user = create!(User {
            name: &name,
            username: &username,
            email: &email,
            password: raw
        })
        .await?;
        self.auth.login(&user).await?;
        email_verifications::send_link(&user).await?;
        self.say("success", format!("✓ Account created! Welcome, {username}."));
        self.say("dim", "redirecting to profile...");
        self.redirect_to = Some(format!("/members/{username}/edit"));
        self.progress = Progress::default();

        Ok(())
    }

    fn clear(&mut self) {
        self.lines.clear();
        self.say("system", GREETING);
        self.clear = true;
    }
}

async fn published_meetup(slug: &str) -> laravel::Result<Option<Meetup>> {
    Meetup::first_where(Meetup::slug.eq(slug) & Meetup::status.eq(MeetupStatus::Published)).await
}

/// Creates the RSVP, or returns `false` when the email already RSVPed to the meetup.
async fn record_rsvp(meetup: &Meetup, name: &str, email: &str, user_id: Option<u64>) -> laravel::Result<bool> {
    match create!(Rsvp {
        meetup_id: meetup.id,
        name,
        email,
        user_id
    })
    .await
    {
        Ok(_) => Ok(true),
        Err(error) if db::is_unique_violation(&error) => Ok(false),
        Err(error) => Err(error),
    }
}

/// PHP's `filter_var($value, FILTER_VALIDATE_EMAIL)`.
async fn is_email(value: &str) -> bool {
    #[derive(Validate)]
    struct Address {
        #[validate(email)]
        value: String,
    }

    Address {
        value: value.to_owned(),
    }
    .validate()
    .await
    .is_ok()
}

/// PHP's `mb_strimwidth($text, 0, $width, '…')`.
fn shorten(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }

    let kept: String = text.chars().take(width - 1).collect();

    format!("{kept}…")
}

/// PHP's `urlencode`: spaces become `+`, and everything but letters, digits, `-`, `_`, and `.` is
/// percent-encoded.
fn urlencoding(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (byte as char).to_string(),
            b' ' => "+".to_owned(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_encodes_like_phps_urlencode() {
        assert_eq!(urlencoding("79 N Pearl St, Albany"), "79+N+Pearl+St%2C+Albany");
    }

    #[test]
    fn it_shortens_like_mb_strimwidth() {
        assert_eq!(shorten("Short", 30), "Short");
        assert_eq!(shorten(&"x".repeat(31), 30), format!("{}…", "x".repeat(29)));
    }
}
