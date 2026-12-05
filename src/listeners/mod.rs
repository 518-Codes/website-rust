//! What the PHP app does as a side effect of a write: its `app/Observers` and
//! `SendHostEventDiscordAlert`, as listeners on the model events.

use laravel::event::{Event, listener};
use laravel::model::{Created, Updated};
use laravel::notification;
use serde_json::json;

use crate::events::{ExampleEvent, HostEventSubmitted};
use crate::mail::PostCommentEmail;
use crate::markdown;
use crate::models::{Meetup, MeetupStatus, Post, PostComment, Rsvp, User};
use crate::notifications::{Guest, MeetupAnnouncement, PostCommented, RsvpConfirmation};
use crate::services::discord;

const GREEN: u32 = 0x5EFC8D;
const AMBER: u32 = 0xFFB627;

/// PHP's `M j, Y g:ia`.
const DATE_TIME: &str = "%b %-d, %Y %-I:%M%P";

#[listener]
pub async fn handle_example(event: Event<ExampleEvent>) {
    tracing::info!(id = event.id, "Example event received");
}

/// PHP's `RsvpObserver::created`: confirms to the member, if they want it, or always to a guest,
/// and tells the organizers.
#[listener]
pub async fn rsvp_created(event: Event<Created<Rsvp>>) -> laravel::Result<()> {
    let rsvp = event.model.clone();
    let meetup = Meetup::find_or_fail(rsvp.meetup_id).await?;
    let member = match rsvp.user_id {
        Some(id) => User::find(id).await?,
        None => None,
    };

    match &member {
        Some(user) if user.notification_preferences().rsvp_confirmation => {
            let confirmation = RsvpConfirmation {
                rsvp: rsvp.clone(),
                meetup: meetup.clone(),
            };
            notification::to(user).queue(confirmation).await?;
        }
        Some(_) => {}
        None => {
            let guest = Guest {
                name: rsvp.name.clone(),
                email: rsvp.email.clone(),
            };
            let confirmation = RsvpConfirmation {
                rsvp: rsvp.clone(),
                meetup: meetup.clone(),
            };
            notification::to(&guest).queue(confirmation).await?;
        }
    }

    let rsvp_count = Rsvp::query().filter(Rsvp::meetup_id.eq(meetup.id)).count().await?;
    let admin_url = laravel::url::to(&format!("/admin/meetups/{}/edit", meetup.id));
    let account = member.map_or_else(
        || "Guest".to_owned(),
        |user| format!("@{}", user.username.unwrap_or_default()),
    );

    discord::send_embed(
        "🎟️ New RSVP",
        json!({
            "title": rsvp.name,
            "color": GREEN,
            "fields": [
                { "name": "Name", "value": rsvp.name, "inline": true },
                { "name": "Email", "value": rsvp.email, "inline": true },
                { "name": "Account", "value": account, "inline": true },
                { "name": "Event", "value": format!("[{}]({admin_url})", meetup.title), "inline": true },
                { "name": "Event Date", "value": meetup.starts_at.format(DATE_TIME), "inline": true },
                { "name": "Total RSVPs", "value": rsvp_count.to_string(), "inline": true },
            ],
        }),
    )
    .await;

    Ok(())
}

/// PHP's `MeetupObserver::updated`: publishing a meetup announces it on Discord and by email to
/// every member who wants announcements. Saving one that was already published does nothing.
#[listener]
pub async fn meetup_updated(event: Event<Updated<Meetup>>) -> laravel::Result<()> {
    let meetup = &event.model;

    if !event.changes.has(Meetup::status)
        || meetup.status != MeetupStatus::Published
        || *event.changes.old(Meetup::status) == MeetupStatus::Published
    {
        return Ok(());
    }

    let admin_url = laravel::url::to(&format!("/admin/meetups/{}/edit", meetup.id));
    let event_url = laravel::url::to(&format!("/events/{}", meetup.slug));
    let rsvp_count = Rsvp::query().filter(Rsvp::meetup_id.eq(meetup.id)).count().await?;

    discord::send_embed(
        "🚀 Meetup published",
        json!({
            "title": meetup.title,
            "url": admin_url,
            "color": GREEN,
            "fields": [
                { "name": "Date", "value": meetup.starts_at.format(DATE_TIME), "inline": true },
                { "name": "Location", "value": meetup.location, "inline": true },
                { "name": "RSVPs so far", "value": rsvp_count.to_string(), "inline": true },
                { "name": "Public URL", "value": event_url, "inline": false },
            ],
        }),
    )
    .await;

    let members: Vec<User> = User::all()
        .await?
        .into_iter()
        .filter(|user| user.notification_preferences().announcements)
        .collect();
    let announcement = MeetupAnnouncement { meetup: meetup.clone() };
    notification::to(&members).queue(announcement).await?;

    Ok(())
}

/// PHP's `UserObserver::created`.
#[listener]
pub async fn user_created(event: Event<Created<User>>) {
    let user = &event.model;

    discord::send_embed(
        "👤 New member registered",
        json!({
            "title": user.name,
            "url": laravel::url::to(&format!("/admin/users/{}/edit", user.id)),
            "color": GREEN,
            "fields": [
                { "name": "Email", "value": user.email, "inline": true },
                { "name": "Username", "value": format!("@{}", user.username.as_deref().unwrap_or_default()), "inline": true },
                { "name": "Joined", "value": user.created_at.format(DATE_TIME), "inline": false },
            ],
        }),
    )
    .await;
}

/// PHP's `SendHostEventDiscordAlert`.
#[listener]
pub async fn host_event_submitted(event: Event<HostEventSubmitted>) {
    let meetup = &event.meetup;

    discord::send_embed(
        "📋 New host event submission",
        json!({
            "title": meetup.title,
            "url": laravel::url::to(&format!("/admin/meetups/{}/edit", meetup.id)),
            "color": AMBER,
            "fields": [
                { "name": "Contact", "value": meetup.contact_email.as_deref().unwrap_or("—"), "inline": true },
                { "name": "Proposed Date", "value": meetup.starts_at.format("%b %-d, %Y"), "inline": true },
                { "name": "Location", "value": meetup.location, "inline": false },
                { "name": "Description", "value": limit(&meetup.description, 300), "inline": false },
            ],
            "footer": { "text": "Review and publish in the admin panel" },
        }),
    )
    .await;
}

/// Emails the post's author about a new comment, and on a reply also the author of the comment it
/// replies to: never the commenter, never one person twice, and only those who want these emails.
#[listener]
pub async fn post_comment_created(event: Event<Created<PostComment>>) -> laravel::Result<()> {
    let comment = &event.model;
    let post = Post::find_or_fail(comment.post_id).await?;
    let commenter = User::find_or_fail(comment.user_id).await?;
    let parent_author = match comment.parent_id {
        Some(parent) => Some(PostComment::find_or_fail(parent).await?.user_id),
        None => None,
    };

    let mut recipients = vec![(post.user_id, false)];
    if let Some(author) = parent_author.filter(|author| *author != post.user_id) {
        recipients.push((author, true));
    }

    for (user_id, is_reply) in recipients {
        if user_id == commenter.id {
            continue;
        }
        let Some(user) = User::find(user_id).await? else {
            continue;
        };
        if !user.wants_comment_emails().await? {
            continue;
        }

        let email = PostCommentEmail {
            commenter: commenter.name.clone(),
            post_title: post.title.clone(),
            excerpt: markdown::excerpt(&comment.body, 300),
            is_reply,
            url: laravel::url::to(&format!("/posts/{}#comment-{}", post.slug, comment.id)),
            preferences_url: laravel::url::to(&format!(
                "/members/{}/edit",
                user.username.as_deref().unwrap_or_default()
            )),
        };
        notification::to(&user).queue(PostCommented { email }).await?;
    }

    Ok(())
}

/// PHP's `Str::limit`.
fn limit(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }

    let kept: String = text.chars().take(width).collect();

    format!("{}...", kept.trim_end())
}
