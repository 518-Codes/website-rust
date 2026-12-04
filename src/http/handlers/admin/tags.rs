//! Filament's `TagResource`: list, create, and edit, with deletes.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde::Serialize;

use super::table::{Selection, TableQuery};
use crate::models::{AdminPolicy, Tag};

#[derive(Serialize)]
struct TagRow {
    id: u64,
    name: String,
    slug: String,
    meetups_count: u64,
}

pub async fn index(Query(query): Query<TableQuery>) -> laravel::Result<Page> {
    let mut tags = Tag::query().with_count(Tag::meetups);
    if let Some(search) = query.search() {
        tags = tags.filter(Tag::name.contains(search) | Tag::slug.contains(search));
    }
    tags = match query.sort(&["name", "meetups_count"]) {
        Some(("name", desc)) => tags.order_by(if desc { Tag::name.desc() } else { Tag::name.asc() }),
        Some((_, desc)) => {
            let count = laravel::db::raw!("(select count(*) from meetup_tag where meetup_tag.tag_id = tags.id)");
            tags.order_by(if desc { count.desc() } else { count.asc() })
        }
        None => tags,
    };
    let tags = tags
        .order_by(Tag::id)
        .paginate(query.per_page())
        .await?
        .with_query_string()
        .map(|tag| TagRow {
            id: tag.id,
            meetups_count: tag.meetups.count(),
            name: tag.name,
            slug: tag.slug,
        });

    Ok(inertia::render("admin/tags/Index", props! { tags, table => query }))
}

pub async fn create() -> Page {
    inertia::render("admin/tags/Form", props! { tag => None::<Tag> })
}

#[laravel::input(fills = Tag)]
pub struct TagForm {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(255))]
    slug: String,
    #[fill(skip)]
    #[serde(default)]
    another: bool,
}

impl ValidatesRequest for TagForm {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.can(AdminPolicy::access_panel, ()).await
    }

    /// The slug is unique, apart from the tag's own on its edit page.
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let mut unique = Rule::unique(Tag::slug);
        if request.route("tag").is_some() {
            let tag: Tag = request.model("tag").await?;
            unique = unique.ignore(tag.id);
        }

        Ok(rules.field("slug", [unique]))
    }
}

pub async fn store(Valid(form): Valid<TagForm>) -> laravel::Result<Redirect> {
    let tag = create!(Tag { ..&form }).await?;

    inertia::flash("toast", "Created")?;
    if form.another {
        return Ok(redirect!(create));
    }
    Ok(redirect!(edit, &tag))
}

pub async fn edit(tag: Tag) -> Page {
    inertia::render("admin/tags/Form", props! { tag => Some(tag) })
}

pub async fn update(mut tag: Tag, Valid(form): Valid<TagForm>) -> laravel::Result<Redirect> {
    update!(tag { ..form }).await?;

    inertia::flash("toast", "Saved")?;
    Ok(redirect!(edit, &tag))
}

/// Deleting a tag only unlinks it: `meetup_tag` cascades.
pub async fn destroy(tag: Tag) -> laravel::Result<Redirect> {
    tag.delete().await?;

    inertia::flash("toast", "Deleted")?;
    Ok(redirect!(index))
}

pub mod selected {
    use super::*;

    pub async fn destroy(Valid(selection): Valid<Selection>) -> laravel::Result<Redirect> {
        Tag::destroy(selection.ids).await?;

        inertia::flash("toast", "Deleted")?;
        Ok(Redirect::back())
    }
}
