//! The site shell: error pages render inside the layout, whichever middleware raised them.

use laravel::config::filesystems::DiskConfig;
use laravel::testing::prelude::*;

#[laravel::test]
async fn unknown_pages_render_the_404_page(app: Application) {
    app.get("/no-such-page")
        .await
        .assert_status(404)
        .assert_see("518.codes")
        .assert_see("› code of conduct");
}

#[laravel::test]
async fn a_forged_request_renders_the_419_page_in_the_layout(app: Application) {
    app.post("/logout")
        .header("sec-fetch-site", "cross-site")
        .await
        .assert_status(419)
        .assert_see("419 · 518.codes")
        .assert_see("› code of conduct");
}

#[laravel::test]
async fn a_missing_storage_file_renders_the_404_page(app: Application) {
    app.get("/storage/meetup-images/no-such-photo.jpg")
        .await
        .assert_status(404)
        .assert_see("518.codes")
        .assert_see("› code of conduct");
}

#[laravel::test]
async fn stored_files_are_served_from_the_public_disk(app: Application) -> laravel::Result<()> {
    let disk = laravel::storage::fake("public")?;
    disk.put("meetup-images/photo.jpg", "jpeg bytes").await?;

    app.get("/storage/meetup-images/photo.jpg")
        .await
        .assert_ok()
        .assert_see("jpeg bytes");

    Ok(())
}

#[laravel::test]
async fn storage_paths_cannot_escape_the_public_disk(app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    let Some(DiskConfig::Local(public)) = config.filesystems.disks.get("public") else {
        panic!("the public disk is a local disk");
    };
    let root = config.app.base_path.join(&public.root);
    let private = config.app.storage_path("app/private");
    let secret = "traversal sentinel 7f3a";
    let _files = Sentinels::place(
        &[
            root.join("../traversal-secret.txt"),
            root.join("../../traversal-secret.txt"),
            private.join("traversal-secret.txt"),
            // Gives `avatars/../..` a real directory to climb out of...
            root.join("avatars/placeholder.txt"),
        ],
        secret,
    )?;
    let absolute = std::fs::canonicalize(root.join("../traversal-secret.txt"))?;

    for path in [
        "/storage/../traversal-secret.txt".to_owned(),
        "/storage/%2e%2e/traversal-secret.txt".to_owned(),
        "/storage/%2e%2e/%2e%2e/traversal-secret.txt".to_owned(),
        "/storage/..%2f..%2ftraversal-secret.txt".to_owned(),
        "/storage/avatars/../../private/traversal-secret.txt".to_owned(),
        format!("/storage/{}", absolute.display()),
        "/storage//etc/passwd".to_owned(),
    ] {
        app.get(&path)
            .await
            .assert_status(404)
            .assert_see("› code of conduct")
            .assert_dont_see(secret)
            .assert_dont_see("root:x:0:0");
    }

    Ok(())
}

/// Files the test places around the public disk, removed again with any directory created for
/// them, even when an assertion fails.
struct Sentinels {
    files: Vec<std::path::PathBuf>,
    directories: Vec<std::path::PathBuf>,
}

impl Sentinels {
    fn place(paths: &[std::path::PathBuf], contents: &str) -> std::io::Result<Self> {
        let mut sentinels = Self {
            files: Vec::new(),
            directories: Vec::new(),
        };
        for path in paths {
            let parent = path.parent().expect("a parent directory");
            if !parent.exists() {
                std::fs::create_dir_all(parent)?;
                sentinels.directories.push(parent.to_owned());
            }
            std::fs::write(path, contents)?;
            sentinels.files.push(path.clone());
        }
        Ok(sentinels)
    }
}

impl Drop for Sentinels {
    fn drop(&mut self) {
        for path in &self.files {
            let _ = std::fs::remove_file(path);
        }
        for directory in self.directories.iter().rev() {
            let _ = std::fs::remove_dir(directory);
        }
    }
}
