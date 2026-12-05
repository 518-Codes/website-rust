//! The members directory, member profiles, and the profile editor.
//!
//! The PHP app builds these as Livewire components (`MembersIndex`, `MemberProfile`,
//! `EditProfile`). The editor's Livewire round trips become one form that `update` saves, plus the
//! API token forms in `member_tokens.rs`.

use std::collections::HashMap;

use laravel::auth::{Auth, Authenticated};
use laravel::http::UploadedFile;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;
use serde_json::{Value, json};

use crate::http::handlers::posts::PostCard;
use crate::models::{
    Experience, Meetup, NotificationPreferences, PersonalAccessToken, Post, Project, Rsvp, Skill, User, UserPolicy,
};

/// A member as the directory shows them.
#[derive(Serialize)]
struct MemberCard {
    name: String,
    username: Option<String>,
    headline: Option<String>,
    initials: String,
    avatar_url: Option<String>,
}

#[laravel::query]
pub struct Search {
    #[default]
    search: String,
}

pub async fn index(Query(filters): Query<Search>) -> laravel::Result<View> {
    let search = filters.search;
    // PHP's `when($search, ..)` skips an empty search and also "0"...
    let searching = !search.is_empty() && search != "0";

    let members = User::query()
        .filter(User::username.is_not_null())
        .when(searching, |query| query.filter(User::name.like(format!("%{search}%"))))
        .order_by(User::name)
        .get()
        .await?;

    let mut cards = Vec::with_capacity(members.len());
    for member in members {
        cards.push(MemberCard {
            initials: member.initials(),
            avatar_url: member.avatar_url().await?,
            name: member.name,
            username: member.username,
            headline: member.headline,
        });
    }

    Ok(view(
        "members.index",
        data! { title => "members · 518.codes", search, members => cards },
    ))
}

pub async fn show(auth: Auth<User>, mut member: User) -> laravel::Result<View> {
    member.load((User::skills, User::experiences, User::projects)).await?;
    member
        .experiences
        .sort_by_key(|experience| std::cmp::Reverse(experience.start_year));

    let is_owner = auth.user().await?.is_some_and(|user| user.id == member.id);
    let attended = attended_meetups(&member).await?;
    let posts = member_posts(&member, is_owner).await?;
    let avatar_url = member.avatar_url().await?;
    let title = format!("{} · 518.codes", member.name);

    Ok(view(
        "members.show",
        data! { title, initials => member.initials(), member, is_owner, attended, posts, avatar_url },
    ))
}

/// The member's published posts, newest first. The member sees their drafts and hidden posts too.
async fn member_posts(member: &User, is_owner: bool) -> laravel::Result<Vec<PostCard>> {
    let posts = member
        .posts()
        .when(!is_owner, |query| query.filter(Post::is_visible()))
        .with(Post::tags)
        .with_count(Post::comments)
        .order_by(Post::published_at.desc())
        .order_by(Post::updated_at.desc())
        .get()
        .await?;

    let mut cards = Vec::with_capacity(posts.len());
    for post in &posts {
        cards.push(PostCard::new(post, post.comments.count()).await?);
    }
    Ok(cards)
}

/// The published meetups the member RSVPed to, in the order they RSVPed.
async fn attended_meetups(member: &User) -> laravel::Result<Vec<Meetup>> {
    let rsvps = member.rsvps().order_by(Rsvp::id).get().await?;
    let ids: Vec<u64> = rsvps.iter().map(|rsvp| rsvp.meetup_id).collect();

    let meetups: HashMap<u64, Meetup> = Meetup::query()
        .filter(Meetup::is_published() & Meetup::id.is_in(&ids))
        .get()
        .await?
        .into_iter()
        .map(|meetup| (meetup.id, meetup))
        .collect();

    Ok(ids.iter().filter_map(|id| meetups.get(id).cloned()).collect())
}

pub async fn edit(auth: Authenticated<User>, mut member: User, request: Request) -> laravel::Result<View> {
    auth.authorize(UserPolicy::update, &member).await?;
    member.load((User::skills, User::experiences, User::projects)).await?;
    member
        .experiences
        .sort_by_key(|experience| std::cmp::Reverse(experience.start_year));

    let tokens = member.tokens().latest(PersonalAccessToken::created_at).get().await?;
    let skill_options = Skill::query().order_by(Skill::name).get().await?;

    // After a rejected save the form shows what was submitted, not what is stored...
    let restoring = request.old::<String>("_editing").is_some();

    let skill_ids: Vec<u64> = if restoring {
        let submitted = request.old::<Vec<String>>("skill_ids").unwrap_or_default();
        submitted.iter().filter_map(|id| id.parse().ok()).collect()
    } else {
        member.skills.iter().map(|skill| skill.id).collect()
    };
    let new_skills = request.old::<Vec<String>>("new_skills").unwrap_or_default();

    let experiences = match request.old::<Value>("experiences") {
        Some(old) if restoring => rows(old),
        _ => Value::Array(
            member
                .experiences
                .iter()
                .map(|experience| {
                    json!({
                        "id": experience.id,
                        "title": experience.title,
                        "company": experience.company,
                        "start_year": experience.start_year.to_string(),
                        "end_year": experience.end_year.map(|year| year.to_string()),
                        "description": experience.description,
                    })
                })
                .collect(),
        ),
    };
    let projects = match request.old::<Value>("projects") {
        Some(old) if restoring => rows(old),
        _ => Value::Array(
            member
                .projects
                .iter()
                .map(|project| {
                    json!({ "id": project.id, "title": project.title, "url": project.url, "description": project.description })
                })
                .collect(),
        ),
    };

    let stored = member.notification_preferences();
    let preferences = if restoring {
        NotificationPreferences {
            rsvp_confirmation: request.old::<String>("pref_rsvp_confirmation").is_some(),
            announcements: request.old::<String>("pref_announcements").is_some(),
            reminders_enabled: request.old::<String>("pref_reminders_enabled").is_some(),
            reminder_timing: request.old::<Vec<String>>("pref_reminder_timing").unwrap_or_default(),
        }
    } else {
        stored
    };
    let comment_emails = if restoring {
        request.old::<String>("pref_post_comments").is_some()
    } else {
        member.wants_comment_emails().await?
    };

    Ok(view(
        "members.edit",
        data! {
            title => "edit profile · 518.codes",
            member,
            skill_options,
            skill_ids,
            new_skills,
            experiences,
            projects,
            tokens,
            preferences,
            comment_emails,
        },
    ))
}

/// A submitted list of rows as an array, whether the form's `rows[0][..]` keys came back as a list
/// or as an object keyed by index.
fn rows(old: Value) -> Value {
    match old {
        Value::Object(map) => {
            let mut entries: Vec<_> = map.into_iter().collect();
            entries.sort_by_key(|(key, _)| key.parse::<u64>().unwrap_or(u64::MAX));
            Value::Array(entries.into_iter().map(|(_, row)| row).collect())
        }
        other => other,
    }
}

#[laravel::input]
#[validate(authorize(UserPolicy::update, route("user")))]
pub struct UpdateProfile {
    #[validate(max_length(255))]
    headline: Option<String>,
    #[validate(max_length(2000))]
    bio: Option<String>,
    #[validate(max_length(255))]
    company: Option<String>,
    #[validate(image, max_kilobytes(2048))]
    avatar: Option<UploadedFile>,
    #[validate(url, max_length(255))]
    website_url: Option<String>,
    #[validate(url, max_length(255))]
    github_url: Option<String>,
    #[validate(url, max_length(255))]
    twitter_url: Option<String>,
    #[validate(url, max_length(255))]
    linkedin_url: Option<String>,
    #[serde(default)]
    #[validate(each(exists(Skill::id)))]
    skill_ids: Vec<u64>,
    #[serde(default)]
    #[validate(each(max_length(255)))]
    new_skills: Vec<String>,
    #[serde(default)]
    experiences: Vec<ExperienceInput>,
    #[serde(default)]
    projects: Vec<ProjectInput>,
    #[serde(default)]
    pref_rsvp_confirmation: bool,
    #[serde(default)]
    pref_announcements: bool,
    #[serde(default)]
    pref_reminders_enabled: bool,
    #[serde(default)]
    #[validate(each(one_of("24h", "1h")))]
    pref_reminder_timing: Vec<String>,
    #[serde(default)]
    pref_post_comments: bool,
}

#[laravel::input]
pub struct ExperienceInput {
    id: Option<u64>,
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(255))]
    company: Option<String>,
    #[validate(required, digits(4), min_value(1970), max_value(2099), label = "start year")]
    start_year: u16,
    #[validate(digits(4), min_value(1970), max_value(2099), label = "end year")]
    end_year: Option<u16>,
    #[validate(max_length(2000))]
    description: Option<String>,
}

#[laravel::input]
pub struct ProjectInput {
    id: Option<u64>,
    #[validate(required, max_length(255))]
    title: String,
    #[validate(url, max_length(255))]
    url: Option<String>,
    #[validate(max_length(2000))]
    description: Option<String>,
}

/// Saves the whole editor at once: the basics, avatar, skills, preferences, experiences, and
/// projects. Entries the form no longer lists are deleted.
pub async fn update(mut member: User, Valid(form): Valid<UpdateProfile>) -> laravel::Result<Redirect> {
    if form.pref_reminders_enabled && form.pref_reminder_timing.is_empty() {
        invalid!(pref_reminder_timing => "The pref reminder timing field is required.");
    }

    let avatar_path = match form.avatar {
        Some(avatar) => Some(avatar.store(User::AVATAR_DIRECTORY).disk(User::AVATAR_DISK).await?),
        None => member.avatar_path.clone(),
    };

    update!(member {
        headline: form.headline,
        bio: form.bio,
        company: form.company,
        avatar_path,
        website_url: form.website_url,
        github_url: form.github_url,
        twitter_url: form.twitter_url,
        linkedin_url: form.linkedin_url,
        stored_notification_preferences: Some(NotificationPreferences {
            rsvp_confirmation: form.pref_rsvp_confirmation,
            announcements: form.pref_announcements,
            reminders_enabled: form.pref_reminders_enabled,
            reminder_timing: form.pref_reminder_timing,
        }),
    })
    .await?;
    member.set_comment_emails(form.pref_post_comments).await?;

    let mut skill_ids = form.skill_ids;
    for name in form.new_skills {
        let skill = find_or_create_skill(&name).await?;
        if let Some(skill) = skill.filter(|skill| !skill_ids.contains(&skill.id)) {
            skill_ids.push(skill.id);
        }
    }
    member.skills().sync(&skill_ids).await?;

    save_experiences(&member, form.experiences).await?;
    save_projects(&member, form.projects).await?;

    Ok(Redirect::to(format!(
        "/members/{}",
        member.username.as_deref().unwrap_or_default()
    )))
}

/// A skill by its slug, creating it from the typed name when no skill has that slug yet.
async fn find_or_create_skill(name: &str) -> laravel::Result<Option<Skill>> {
    let name = name.trim();
    let slug = name.slug();
    if slug.is_empty() {
        return Ok(None);
    }

    let skill = Skill::first_or_create(Skill::slug.eq(&slug), create!(Skill { name, slug: &slug, .. })).await?;

    Ok(Some(skill))
}

async fn save_experiences(member: &User, submitted: Vec<ExperienceInput>) -> laravel::Result<()> {
    let mut existing: HashMap<u64, Experience> = member
        .experiences()
        .get()
        .await?
        .into_iter()
        .map(|experience| (experience.id, experience))
        .collect();

    let kept: Vec<u64> = submitted.iter().filter_map(|input| input.id).collect();
    let removed: Vec<u64> = existing.keys().copied().filter(|id| !kept.contains(id)).collect();
    Experience::destroy(removed).await?;

    for input in submitted {
        let company = input.company.unwrap_or_default();

        match input.id.and_then(|id| existing.remove(&id)) {
            Some(mut experience) => {
                update!(experience {
                    title: input.title,
                    company,
                    start_year: input.start_year,
                    end_year: input.end_year,
                    description: input.description,
                })
                .await?;
            }
            None => {
                create!(member.experiences() {
                    title: input.title,
                    company,
                    start_year: input.start_year,
                    end_year: input.end_year,
                    description: input.description,
                })
                .await?;
            }
        }
    }

    Ok(())
}

async fn save_projects(member: &User, submitted: Vec<ProjectInput>) -> laravel::Result<()> {
    let mut existing: HashMap<u64, Project> = member
        .projects()
        .get()
        .await?
        .into_iter()
        .map(|project| (project.id, project))
        .collect();

    let kept: Vec<u64> = submitted.iter().filter_map(|input| input.id).collect();
    let removed: Vec<u64> = existing.keys().copied().filter(|id| !kept.contains(id)).collect();
    Project::destroy(removed).await?;

    for input in submitted {
        match input.id.and_then(|id| existing.remove(&id)) {
            Some(mut project) => {
                update!(project {
                    title: input.title,
                    url: input.url,
                    description: input.description
                })
                .await?;
            }
            None => {
                create!(member.projects() { title: input.title, url: input.url, description: input.description })
                    .await?;
            }
        }
    }

    Ok(())
}
