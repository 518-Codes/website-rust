use laravel::auth::{Auth, Authenticated};
use laravel::http::{Method, Next, middleware};
use laravel::prelude::*;

use crate::http::handlers::admin::{dashboard, session};
use crate::models::{AdminPolicy, User};

/// Filament's `Authenticate`: a guest goes to the panel's own login page (`/admin/login`), which
/// sends them back to the page they wanted once they log in.
#[middleware]
pub async fn authenticate_admin(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if auth.check().await? {
        return Ok(next.run(request).await);
    }

    if *request.method() == Method::GET {
        // The session key `Authenticate` and `Redirect::intended` share...
        request.session()?.put("url.intended", request.full_url());
    }

    Ok(redirect!(session::create).into_response())
}

/// Lets only admins (`users.is_admin`) through, as Filament's `canAccessPanel` did. Run it after
/// `authenticate_admin`, which sends guests to the login page.
#[middleware]
pub async fn require_admin(user: Authenticated<User>, request: Request, next: Next) -> laravel::Result<Response> {
    user.authorize(AdminPolicy::access_panel, ()).await?;

    Ok(next.run(request).await)
}

/// Sends someone who's already logged in from the panel's login page into the panel, as
/// Filament does.
#[middleware]
pub async fn redirect_to_panel(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if auth.check().await? {
        return Ok(redirect!(dashboard::show).into_response());
    }

    Ok(next.run(request).await)
}
