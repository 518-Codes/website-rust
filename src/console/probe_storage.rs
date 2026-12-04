use laravel::config::filesystems::DiskConfig;
use laravel::console::{Console, command};
use laravel::storage;

use crate::models::User;

/// A 1×1 PNG.
const PIXEL: [u8; 70] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49,
    0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x78, 0x11, 0x25, 0xf0, 0x1f, 0x00, 0x05, 0xd2, 0x02, 0x52, 0x75, 0x2e, 0xe8,
    0x7a, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// Store a tiny PNG where member avatars go, print its path and URL, or delete one you stored.
#[command("storage:probe")]
pub async fn probe_storage(
    /// Delete this file, which must be one a probe stored, instead of storing a new one.
    #[arg(long, value_name = "PATH")]
    delete: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let disk = storage::disk(User::AVATAR_DISK)?;

    if let Some(path) = delete {
        let probe = path
            .strip_prefix(User::AVATAR_DIRECTORY)
            .and_then(|name| name.strip_prefix("/probe-"));
        if !probe.is_some_and(|name| name.ends_with(".png") && !name.contains('/')) {
            console.error(format!(
                "Only a probe's file can be deleted: {}/probe-*.png",
                User::AVATAR_DIRECTORY
            ));

            return Ok(1);
        }
        disk.delete(&path).await?;
        console.line(format!("Deleted: {path}"));

        return Ok(0);
    }

    let driver = match laravel::config().filesystems.disks.get(User::AVATAR_DISK) {
        Some(DiskConfig::Local(_)) => "local directory",
        Some(DiskConfig::S3(_)) => "S3 bucket",
        Some(DiskConfig::LaravelCloud(_)) => "Laravel Cloud bucket",
        Some(DiskConfig::ReadThrough(_)) => "read-through",
        None => "missing",
    };
    let path = format!(
        "{}/probe-{}.png",
        User::AVATAR_DIRECTORY,
        laravel::str::random(24).to_lowercase()
    );
    disk.put(&path, PIXEL.to_vec()).await?;

    console.line(format!("Disk: {} ({driver})", User::AVATAR_DISK));
    console.line(format!("Stored: {path}"));
    console.line(format!("URL: {}", disk.url(&path).await?));

    Ok(0)
}
