use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::User;

/// The logged-in user as the layout shows them: no hashes or tokens.
#[derive(Serialize)]
struct LayoutUser {
    id: u64,
    username: Option<String>,
    name: String,
    is_admin: bool,
}

/// Shares what the site layout needs on every page: the canonical URL, the active nav section,
/// and the logged-in user.
#[middleware]
pub async fn share_layout(request: Request, next: Next) -> laravel::Result<Response> {
    let path = request.path().to_owned();
    let user: Option<User> = request.user().await?;

    // PHP's `url()->current()` has no trailing slash, even for the home page...
    laravel::view::share("current_url", request.url().trim_end_matches('/'));
    laravel::view::share("current_path", &path);
    laravel::view::share("nav_section", nav_section(&path));
    laravel::view::share(
        "auth_user",
        user.map(|user| LayoutUser {
            id: user.id,
            username: user.username,
            name: user.name,
            is_admin: user.is_admin,
        }),
    );

    Ok(next.run(request).await)
}

/// The nav link the PHP layout marks active: `request()->is('events*')` and so on.
fn nav_section(path: &str) -> Option<&'static str> {
    let path = path.trim_start_matches('/');
    if path.starts_with("events") {
        Some("events")
    } else if path.starts_with("members") {
        Some("members")
    } else if path.starts_with("posts") {
        Some("posts")
    } else if path.starts_with("gallery") {
        Some("gallery")
    } else if path == "host" {
        Some("host")
    } else {
        None
    }
}
