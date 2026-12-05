use std::collections::BTreeMap;

use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::storage;
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};

use super::LocalDateTime;

/// What an upload is for, which decides where its file goes and what it may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum UploadKind {
    GalleryPhoto,
    GalleryThumbnail,
    PostImage,
}

impl UploadKind {
    const MEGABYTE: u64 = 1024 * 1024;

    fn directory(self, user_id: u64) -> String {
        match self {
            Self::GalleryPhoto => "gallery".to_owned(),
            Self::GalleryThumbnail => "gallery/thumbs".to_owned(),
            Self::PostImage => format!("posts/{user_id}"),
        }
    }

    /// The most a file may weigh. The browser shrinks photos to 2400px wide before it uploads them,
    /// so these are generous.
    pub fn max_bytes(self) -> u64 {
        match self {
            Self::GalleryPhoto => 8 * Self::MEGABYTE,
            Self::GalleryThumbnail => Self::MEGABYTE,
            Self::PostImage => 10 * Self::MEGABYTE,
        }
    }

    /// The file's extension when it has this content type, or `None` when the kind doesn't take it.
    fn extension(self, content_type: &str) -> Option<&'static str> {
        match (self, content_type) {
            (_, "image/jpeg") => Some("jpg"),
            (Self::PostImage, "image/png") => Some("png"),
            _ => None,
        }
    }
}

/// An upload the app signed a URL for. The browser sends the file straight to the bucket, so the
/// row is the app's record that it issued the key to this user for this purpose. A row is deleted
/// when its file is used, and the rest are cleaned up by `uploads:prune`.
#[model(table = "rust_pending_uploads")]
pub struct PendingUpload {
    pub id: u64,
    pub user_id: u64,
    pub kind: UploadKind,
    pub path: String,
    pub content_type: String,
    pub expires_at: LocalDateTime,
    pub created_at: LocalDateTime,
}

/// Where the browser sends a file: the request it makes with the file as the body.
#[derive(Serialize)]
pub struct UploadTarget {
    pub path: String,
    pub url: String,
    pub method: String,
    pub headers: BTreeMap<String, String>,
}

/// Why an upload can't be used.
#[derive(Debug, PartialEq, Eq)]
pub enum Rejection {
    NotIssued,
    Missing,
    TooLarge,
    WrongType,
}

impl Rejection {
    pub fn message(&self) -> &'static str {
        match self {
            Self::NotIssued => "This upload didn't come from the upload form, or it expired. Choose the photo again.",
            Self::Missing => "The upload didn't finish. Try again.",
            Self::TooLarge => {
                "That image is too large. Photos are scaled down in your browser first, so try another browser or a smaller photo."
            }
            Self::WrongType => "That file isn't a JPEG or PNG image. Upload a JPEG, PNG, GIF, or WebP photo.",
        }
    }
}

impl PendingUpload {
    /// The disk uploads go to: the bucket on Laravel Cloud.
    pub const DISK: &'static str = "public";

    /// How long a signed URL works. The browser uses it a moment after it gets it.
    const URL_LIFETIME_MINUTES: i64 = 10;

    /// How long after it's issued an upload may still be attached to a photo or post. The browser
    /// takes minutes at most; the rest is slack for a form someone fills in slowly.
    const USABLE_HOURS: i64 = 1;

    /// A random key for a file of this kind, for `content_type`, with a signed request to upload to
    /// it and a row remembering that it was issued. A kind that doesn't take that content type is a
    /// `422`.
    pub async fn issue(user_id: u64, kind: UploadKind, content_type: &str) -> laravel::Result<UploadTarget> {
        let Some(extension) = kind.extension(content_type) else {
            return Err(laravel::abort(422));
        };
        let path = format!(
            "{}/{}.{extension}",
            kind.directory(user_id),
            laravel::str::random(32).to_lowercase()
        );
        let signed = storage::disk(Self::DISK)?
            .temporary_upload_url(&path, Self::URL_LIFETIME_MINUTES.minutes())
            .await?;
        let expires_at = laravel::now()
            .checked_add(Self::USABLE_HOURS.hours())
            .expect("an hour from now is in range");
        create!(PendingUpload {
            user_id,
            kind,
            path: &path,
            content_type,
            expires_at: LocalDateTime::from(expires_at),
        })
        .await?;

        let mut headers: BTreeMap<String, String> = signed
            .headers
            .iter()
            .filter_map(|(name, value)| Some((name.to_string(), value.to_str().ok()?.to_owned())))
            .collect();
        headers.insert("content-type".to_owned(), content_type.to_owned());

        Ok(UploadTarget {
            path,
            url: signed.url,
            method: signed.method.to_string(),
            headers,
        })
    }

    /// The upload at `path`, if this user was issued it for this purpose, has it still in time, and
    /// its file arrived and is within the limits. A file that breaks a limit is deleted along with
    /// its row; the signed URL can't limit what a browser sends, so this is where limits apply, from
    /// the bucket's own record of the file without downloading it.
    pub async fn verify(
        user_id: u64,
        kind: UploadKind,
        path: &str,
    ) -> laravel::Result<Result<PendingUpload, Rejection>> {
        let pending = PendingUpload::query()
            .filter(
                PendingUpload::user_id.eq(user_id)
                    & PendingUpload::kind.eq(kind)
                    & PendingUpload::path.eq(path)
                    & PendingUpload::expires_at.gt(LocalDateTime::now()),
            )
            .first()
            .await?;
        let Some(pending) = pending else {
            return Ok(Err(Rejection::NotIssued));
        };

        let metadata = match storage::disk(Self::DISK)?.metadata(path).await {
            Ok(metadata) => metadata,
            Err(error) if error.is::<storage::NotFound>() => return Ok(Err(Rejection::Missing)),
            Err(error) => return Err(error),
        };
        let content_type = metadata
            .content_type
            .as_deref()
            .and_then(|content_type| content_type.split(';').next())
            .map(|content_type| content_type.trim().to_ascii_lowercase());
        let rejection = if metadata.size > kind.max_bytes() {
            Rejection::TooLarge
        } else if !content_type.is_some_and(|content_type| kind.extension(&content_type).is_some()) {
            Rejection::WrongType
        } else {
            return Ok(Ok(pending));
        };

        pending.discard().await?;

        Ok(Err(rejection))
    }

    /// Deletes this upload's file and row, such as when a sibling upload of a photo failed.
    pub async fn discard(self) -> laravel::Result<()> {
        storage::disk(Self::DISK)?.delete(&self.path).await?;
        self.delete().await
    }

    /// Like [`discard`](Self::discard) for the upload at `path` that this user was issued, and
    /// nothing at all when they weren't, so a made-up path can't delete anyone's file.
    pub async fn discard_issued(user_id: u64, path: &str) -> laravel::Result<()> {
        let pending = PendingUpload::query()
            .filter(PendingUpload::user_id.eq(user_id) & PendingUpload::path.eq(path))
            .first()
            .await?;
        match pending {
            Some(pending) => pending.discard().await,
            None => Ok(()),
        }
    }
}
