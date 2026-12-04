use laravel::auth::Authenticated;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::User;

/// Lets only admins (`users.is_admin`) through, as Filament's `canAccessPanel` did. Run it after
/// `Authenticate`, which sends guests to the login page.
#[middleware]
pub async fn require_admin(user: Authenticated<User>, request: Request, next: Next) -> laravel::Result<Response> {
    laravel::abort_unless(user.is_admin, 403)?;

    Ok(next.run(request).await)
}
