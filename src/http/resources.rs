//! The PHP app's JSON API resources (`app/Http/Resources`), field for field and in the same
//! order. Times are New York time with their offset, as Carbon's `toIso8601String` writes them.

use laravel::pagination::Paginator;
use laravel::url;
use serde_json::{Value, json};

use crate::http::php_json::float;
use crate::models::{Meetup, User};

/// `MeetupMapResource`: a meetup as the region map plots it.
pub fn map_event(meetup: &Meetup) -> Value {
    json!({
        "slug": meetup.slug,
        "title": meetup.title,
        "location": meetup.location,
        "lat": meetup.latitude_f64().map(float),
        "lng": meetup.longitude_f64().map(float),
        "starts_at": meetup.starts_at.iso8601(),
        "url": url::to(&format!("/events/{}", path_segment(&meetup.slug))),
    })
}

/// `V1\EventResource`. The meetup's tags and RSVP count must be loaded.
pub fn event(meetup: &Meetup) -> Value {
    json!({
        "slug": meetup.slug,
        "title": meetup.title,
        "description": meetup.plain_description(),
        "what_to_expect": meetup.plain_what_to_expect(),
        "starts_at": meetup.starts_at.iso8601(),
        "ends_at": meetup.ends_at.map(|ends_at| ends_at.iso8601()),
        "venue": {
            "location": meetup.location,
            "latitude": meetup.latitude_f64().map(float),
            "longitude": meetup.longitude_f64().map(float),
        },
        "tags": meetup.tags.iter().map(|tag| tag.name.as_str()).collect::<Vec<_>>(),
        "rsvp_count": meetup.rsvps.count(),
        "url": url::to(&format!("/events/{}", path_segment(&meetup.slug))),
    })
}

/// `V1\MemberResource`: a member's public profile. With `profile`, it adds the member's skills,
/// experiences, and projects, which must be loaded, as the PHP resource does when they're loaded.
pub fn member(user: &User, profile: bool) -> Value {
    let mut member = json!({
        "username": user.username,
        "name": user.name,
        "headline": user.headline,
        "bio": user.bio,
        "company": user.company,
        "avatar_url": user.avatar_path.as_deref().map(avatar_url),
        "links": {
            "website": user.website_url,
            "github": user.github_url,
            "twitter": user.twitter_url,
            "linkedin": user.linkedin_url,
        },
    });
    let fields = member.as_object_mut().expect("a member is an object");
    if profile {
        fields.insert(
            "skills".into(),
            json!(user.skills.iter().map(|skill| skill.name.as_str()).collect::<Vec<_>>()),
        );
        let experiences: Vec<Value> = user
            .experiences
            .iter()
            .map(|experience| {
                json!({
                    "title": experience.title,
                    "company": experience.company,
                    "start_year": experience.start_year,
                    "end_year": experience.end_year,
                    "description": experience.description,
                })
            })
            .collect();
        fields.insert("experiences".into(), json!(experiences));
        let projects: Vec<Value> = user
            .projects
            .iter()
            .map(|project| json!({ "title": project.title, "url": project.url, "description": project.description }))
            .collect();
        fields.insert("projects".into(), json!(projects));
    }
    fields.insert("member_since".into(), json!(user.created_at.iso8601()));
    let username = user.username.as_deref().unwrap_or_default();
    fields.insert(
        "url".into(),
        json!(url::to(&format!("/members/{}", path_segment(username)))),
    );
    member
}

/// `V1\MeResource`: the member's own profile, with their email and notification settings.
pub fn me(user: &User, profile: bool) -> Value {
    let preferences = user.notification_preferences();
    let mut me = member(user, profile);
    let fields = me.as_object_mut().expect("a member is an object");
    fields.insert("email".into(), json!(user.email));
    fields.insert(
        "notification_preferences".into(),
        json!({
            "rsvp_confirmation": preferences.rsvp_confirmation,
            "announcements": preferences.announcements,
            "reminders_enabled": preferences.reminders_enabled,
            "reminder_timing": preferences.reminder_timing,
        }),
    );
    me
}

/// A resource wrapped in `data`, as the v1 resources are.
pub fn wrap(resource: Value) -> Value {
    json!({ "data": resource })
}

/// A paginated resource collection: `data` with Laravel's `links` and `meta`.
pub fn paginated<T>(page: &Paginator<T>, resource: impl Fn(&T) -> Value) -> Value {
    let shape = Paginator::new(
        vec![(); page.items().len()],
        page.total(),
        page.per_page(),
        page.current_page(),
    );
    let paginator = serde_json::to_value(shape).expect("a paginator serializes");
    json!({
        "data": page.items().iter().map(resource).collect::<Vec<_>>(),
        "links": {
            "first": paginator["first_page_url"],
            "last": paginator["last_page_url"],
            "prev": paginator["prev_page_url"],
            "next": paginator["next_page_url"],
        },
        "meta": {
            "current_page": paginator["current_page"],
            "from": paginator["from"],
            "last_page": paginator["last_page"],
            "links": paginator["links"],
            "path": paginator["path"],
            "per_page": paginator["per_page"],
            "to": paginator["to"],
            "total": paginator["total"],
        },
    })
}

/// `Storage::url` on the PHP app's default `local` disk, which serves files from `/storage`.
fn avatar_url(path: &str) -> String {
    format!("/storage/{path}")
}

/// A route parameter as Laravel's URL generator encodes it. Slugs and usernames are letters,
/// numbers, dashes, and underscores, so only non-ASCII letters need encoding.
fn path_segment(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii() {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}
