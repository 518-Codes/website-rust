//! Filament's `SkillResource`: list, create, and edit, with deletes.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde::Serialize;

use super::table::{Selection, TableQuery};
use crate::models::{AdminPolicy, Skill};

#[derive(Serialize)]
struct SkillRow {
    id: u64,
    name: String,
    slug: String,
    users_count: u64,
}

pub async fn index(Query(query): Query<TableQuery>) -> laravel::Result<Page> {
    let mut skills = Skill::query().with_count(Skill::users);
    if let Some(search) = query.search() {
        skills = skills.filter(Skill::name.contains(search));
    }
    skills = match query.sort(&["name"]) {
        Some((_, desc)) => skills.order_by(if desc { Skill::name.desc() } else { Skill::name.asc() }),
        None => skills,
    };
    let skills = skills
        .order_by(Skill::id)
        .paginate(query.per_page())
        .await?
        .with_query_string()
        .map(|skill| SkillRow {
            id: skill.id,
            users_count: skill.users.count(),
            name: skill.name,
            slug: skill.slug,
        });

    Ok(inertia::render("admin/skills/Index", props! { skills, table => query }))
}

pub async fn create() -> Page {
    inertia::render("admin/skills/Form", props! { skill => None::<Skill> })
}

#[laravel::input(fills = Skill)]
pub struct SkillForm {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(255))]
    slug: String,
    #[fill(skip)]
    #[serde(default)]
    another: bool,
}

impl ValidatesRequest for SkillForm {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.can(AdminPolicy::access_panel, ()).await
    }

    /// The slug is unique, apart from the skill's own on its edit page.
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let mut unique = Rule::unique(Skill::slug);
        if request.route("skill").is_some() {
            let skill: Skill = request.model("skill").await?;
            unique = unique.ignore(skill.id);
        }

        Ok(rules.field("slug", [unique]))
    }
}

pub async fn store(Valid(form): Valid<SkillForm>) -> laravel::Result<Redirect> {
    let skill = create!(Skill { ..&form }).await?;

    inertia::flash("toast", "Created")?;
    if form.another {
        return Ok(redirect!(create));
    }
    Ok(redirect!(edit, &skill))
}

pub async fn edit(skill: Skill) -> Page {
    inertia::render("admin/skills/Form", props! { skill => Some(skill) })
}

pub async fn update(mut skill: Skill, Valid(form): Valid<SkillForm>) -> laravel::Result<Redirect> {
    update!(skill { ..form }).await?;

    inertia::flash("toast", "Saved")?;
    Ok(redirect!(edit, &skill))
}

/// Deleting a skill only unlinks it from members: `skill_user` cascades.
pub async fn destroy(skill: Skill) -> laravel::Result<Redirect> {
    skill.delete().await?;

    inertia::flash("toast", "Deleted")?;
    Ok(redirect!(index))
}

pub mod selected {
    use super::*;

    pub async fn destroy(Valid(selection): Valid<Selection>) -> laravel::Result<Redirect> {
        Skill::destroy(selection.ids).await?;

        inertia::flash("toast", "Deleted")?;
        Ok(Redirect::back())
    }
}
