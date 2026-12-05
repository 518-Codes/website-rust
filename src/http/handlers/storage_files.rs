use laravel::prelude::*;
use laravel::storage::{self, FileResponse};

/// Serves the `public` disk at `/storage` as the framework's mount does, but as a web route, so a
/// missing file gets the site's 404 page like the PHP app's, rather than the bare one the mount
/// answers outside the web middleware. As the more specific route, it also answers
/// `/storage/private/local`, which only signed URLs use and this app never generates. On Laravel
/// Cloud the `public` disk is the bucket, so the route streams the file from it.
pub async fn show(Params(path): Params<String>) -> laravel::Result<FileResponse> {
    storage::disk("public")?
        .response(&path)
        .map_err(|_| laravel::abort(404))
}

#[laravel::query]
pub struct SignedUpload {
    operation: String,
}

/// Saves the file a browser sends to a URL that `temporary_upload_url` signed for the `public` disk,
/// when it's a local one. On Laravel Cloud such a URL points at the bucket, so nothing arrives here.
/// The signature on the route is the authorization. The framework's own mount would take the
/// request, but this route's `GET` hides it from `PUT`s.
pub async fn update(
    Params(path): Params<String>,
    Query(signed): Query<SignedUpload>,
    request: Request,
) -> laravel::Result<StatusCode> {
    if signed.operation != "upload" {
        return Err(laravel::abort(404));
    }
    let contents = request.content().or_abort(400)?;
    storage::disk("public")?.put(&path, contents).await?;

    Ok(StatusCode::NO_CONTENT)
}
