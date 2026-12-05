use laravel::http::{Method, Next, middleware};
use laravel::prelude::*;

use crate::http::handlers::email_verifications;
use crate::models::User;

/// Lets through only members who verified their email: the others go to the notice page, which
/// sends them back once they open the link. A request that wants JSON gets a `403`. Run it after
/// `Authenticate`.
#[middleware]
pub async fn require_verified_email(
    Authenticated(user): Authenticated<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if user.has_verified_email() {
        return Ok(next.run(request).await);
    }

    if request.expects_json() {
        return Err(laravel::abort(403));
    }
    if *request.method() == Method::GET {
        request.session()?.put("url.intended", request.full_url());
    }

    Ok(redirect!(email_verifications::create).into_response())
}
