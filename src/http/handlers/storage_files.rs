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
