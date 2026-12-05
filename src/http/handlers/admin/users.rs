//! Filament's `UserResource`: the list and the edit page with its admin-access toggle.

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use super::table::TableQuery;
use crate::models::{AdminPolicy, LocalDateTime, User};

#[derive(Serialize)]
struct UserRow {
    id: u64,
    name: String,
    email: String,
    username: Option<String>,
    is_admin: bool,
    email_verified: bool,
}

impl From<User> for UserRow {
    fn from(user: User) -> Self {
        Self {
            email_verified: user.has_verified_email(),
            id: user.id,
            name: user.name,
            email: user.email,
            username: user.username,
            is_admin: user.is_admin,
        }
    }
}

pub async fn index(Query(query): Query<TableQuery>) -> laravel::Result<Page> {
    let mut users = User::query();
    if let Some(search) = query.search() {
        users =
            users.filter(User::name.contains(search) | User::email.contains(search) | User::username.contains(search));
    }
    users = match query.sort(&["name"]) {
        Some((_, desc)) => users.order_by(if desc { User::name.desc() } else { User::name.asc() }),
        None => users,
    };
    let users = users
        .order_by(User::id)
        .paginate(query.per_page())
        .await?
        .with_query_string()
        .map(UserRow::from);

    Ok(inertia::render("admin/users/Index", props! { users, table => query }))
}

pub async fn edit(user: User) -> Page {
    inertia::render("admin/users/Edit", props! { user => UserRow::from(user) })
}

/// The edit form. Only these columns: the password, profile, and preferences stay the member's.
#[laravel::input(fills = User)]
#[validate(authorize(AdminPolicy::access_panel))]
pub struct UserForm {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, email, max_length(255), unique(User::email, ignore = route("user")))]
    email: String,
    #[validate(max_length(255), unique(User::username, ignore = route("user")))]
    username: Option<String>,
    #[serde(default)]
    is_admin: bool,
    /// Only members with a verified email may write posts and comments. Turning it on keeps the
    /// original verification time.
    #[serde(default)]
    #[fill(skip)]
    email_verified: bool,
}

pub async fn update(mut user: User, Valid(form): Valid<UserForm>) -> laravel::Result<Redirect> {
    let email_verified_at = match (form.email_verified, user.email_verified_at) {
        (false, _) => None,
        (true, Some(at)) => Some(at),
        (true, None) => Some(LocalDateTime::now()),
    };
    update!(user {
        email_verified_at,
        ..&form
    })
    .await?;

    inertia::flash("toast", "Saved")?;
    Ok(redirect!(edit, &user))
}
