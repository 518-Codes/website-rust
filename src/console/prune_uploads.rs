use laravel::console::{Console, command};
use laravel::storage;
use laravel::time::ToSpan;

use crate::models::{GalleryPhoto, LocalDateTime, PendingUpload, Post};

/// How long an upload gets to be attached to something before it counts as abandoned.
const GRACE_HOURS: i64 = 24;

/// Delete the uploads the app signed URLs for that no photo or post uses a day later. Only keys the
/// app issued are ever deleted, so objects it didn't issue, such as avatars and older images, stay.
#[command("uploads:prune")]
pub async fn prune_uploads(console: &mut Console) -> laravel::Result<u8> {
    let cutoff = LocalDateTime::from(
        laravel::now()
            .checked_sub(GRACE_HOURS.hours())
            .expect("a day ago is in range"),
    );
    let disk = storage::disk(PendingUpload::DISK)?;
    let mut deleted = 0;

    loop {
        let batch = PendingUpload::query()
            .filter(PendingUpload::created_at.lt(cutoff))
            .order_by(PendingUpload::id)
            .limit(200)
            .get()
            .await?;
        if batch.is_empty() {
            break;
        }

        for upload in batch {
            if !is_used(&upload.path).await? && is_ours(&upload.path) {
                disk.delete(&upload.path).await?;
                deleted += 1;
            }
            upload.delete().await?;
        }
    }
    console.line(format!("Deleted {deleted} unused uploads."));

    Ok(0)
}

/// Whether a photo, a cover, or the text of a post refers to the file.
async fn is_used(path: &str) -> laravel::Result<bool> {
    let photo = GalleryPhoto::query()
        .filter(GalleryPhoto::path.eq(path) | GalleryPhoto::thumbnail_path.eq(path))
        .exists()
        .await?;
    if photo {
        return Ok(true);
    }

    Post::query()
        .filter(Post::cover_image_path.eq(Some(path.to_owned())) | Post::body.contains(path))
        .exists()
        .await
}

fn is_ours(path: &str) -> bool {
    [GalleryPhoto::DIRECTORY, Post::IMAGE_DIRECTORY]
        .iter()
        .any(|directory| path.strip_prefix(directory).is_some_and(|rest| rest.starts_with('/')))
}
