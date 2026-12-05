//! Member avatars on Laravel Cloud, where the R2 bucket is attached as the default `public` disk.
//! A small in-process bucket stands in for R2, so the tests see the requests the app makes.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Mutex, OnceLock};

use app::models::{PersonalAccessToken, User};
use laravel::config::filesystems::DiskConfig;
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

const BUCKET_URL: &str = "https://fls-518.laravel.cloud";

/// Speaks enough of S3's path-style API (`PUT`, `GET`, `HEAD` of `/{bucket}/{key}`) for the
/// Laravel Cloud disk.
struct Bucket {
    endpoint: String,
    objects: Mutex<HashMap<String, Vec<u8>>>,
    /// Every key any test asked for. The tests share the bucket and run in parallel, so a test
    /// checks for its own keys rather than counting requests.
    requested: Mutex<Vec<String>>,
}

fn bucket() -> &'static Bucket {
    static BUCKET: OnceLock<&'static Bucket> = OnceLock::new();

    BUCKET.get_or_init(|| {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let bucket: &'static Bucket = Box::leak(Box::new(Bucket {
            endpoint: format!("http://{}", listener.local_addr().expect("an address")),
            objects: Mutex::default(),
            requested: Mutex::default(),
        }));
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                std::thread::spawn(move || bucket.serve(stream));
            }
        });
        bucket
    })
}

impl Bucket {
    fn serve(&self, stream: TcpStream) {
        let mut reader = BufReader::new(stream);
        let mut request_line = String::new();
        reader.read_line(&mut request_line).expect("a request line");
        let mut parts = request_line.split_whitespace();
        let (method, path) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
        let key = path
            .trim_start_matches("/fls-518/")
            .split('?')
            .next()
            .unwrap_or_default();
        self.requested.lock().unwrap().push(key.to_owned());

        let mut length = 0;
        loop {
            let mut header = String::new();
            reader.read_line(&mut header).expect("a header line");
            if header.trim().is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).expect("a request body");

        let mut objects = self.objects.lock().unwrap();
        let (status, body) = match method {
            "PUT" => {
                objects.insert(key.to_owned(), body);
                ("200 OK", Vec::new())
            }
            "DELETE" => {
                objects.remove(key);
                ("204 No Content", Vec::new())
            }
            _ => match objects.get(key) {
                Some(object) => ("200 OK", object.clone()),
                None => (
                    "404 Not Found",
                    b"<Error><Code>NoSuchKey</Code><Message>missing</Message></Error>".to_vec(),
                ),
            },
        };
        let head = format!(
            "HTTP/1.1 {status}\r\ncontent-length: {}\r\ncontent-type: application/octet-stream\r\nconnection: close\r\n\r\n",
            body.len()
        );
        let mut stream = reader.into_inner();
        stream.write_all(head.as_bytes()).expect("a response head");
        if method != "HEAD" {
            stream.write_all(&body).expect("a response body");
        }
    }

    fn get(&self, key: &str) -> Option<Vec<u8>> {
        self.objects.lock().unwrap().get(key).cloned()
    }
}

/// The environment Laravel Cloud gives an environment with the bucket attached as its default
/// disk named `public`: the shape of `LARAVEL_CLOUD_DISK_CONFIG`, with a dummy key and the test
/// bucket as the endpoint.
fn on_cloud() -> Application {
    let config = format!(
        r#"[{{"disk":"public","is_default":true,"bucket":"fls-518","access_key_id":"key",
            "access_key_secret":"secret","default_region":"auto","endpoint":"{}",
            "url":"{BUCKET_URL}","use_path_style_endpoint":false}}]"#,
        bucket().endpoint
    );

    app::testing::configure()
        .with_env("LARAVEL_CLOUD_DISK_CONFIG", config)
        .with_env("FILESYSTEM_DISK", "public")
        .create()
}

async fn ada() -> laravel::Result<User> {
    create!(User::factory() { name: "Ada Lovelace", username: "ada" }).await
}

#[laravel::test(app = on_cloud)]
async fn a_public_bucket_replaces_the_local_public_disk(_app: Application) -> laravel::Result<()> {
    let config = laravel::config();

    assert_eq!(config.filesystems.default, "public");
    let Some(DiskConfig::LaravelCloud(disk)) = config.filesystems.disks.get("public") else {
        panic!("the bucket is the public disk");
    };
    assert_eq!(disk.bucket, "fls-518");
    assert_eq!(disk.public_url.as_deref(), Some(BUCKET_URL));
    let mut ada = ada().await?;
    update!(ada {
        avatar_path: Some("avatars/a.png".to_owned())
    })
    .await?;
    assert_eq!(
        ada.avatar_url().await?.as_deref(),
        Some("https://fls-518.laravel.cloud/avatars/a.png")
    );

    Ok(())
}

#[laravel::test(app = on_cloud)]
async fn an_uploaded_avatar_lands_in_the_bucket_and_is_served_from_its_url(app: Application) -> laravel::Result<()> {
    let ada = ada().await?;

    app.post("/members/ada")
        .acting_as(&ada)
        .attach("avatar", Attachment::from_path("tests/fixtures/avatar.png"))
        .await
        .assert_redirect_to("/members/ada");

    let path = User::find_or_fail(ada.id)
        .await?
        .avatar_path
        .expect("the upload's path is saved");
    assert!(path.starts_with("avatars/") && path.ends_with(".png"), "{path}");
    assert_eq!(
        bucket().get(&path).expect("the bucket received the file"),
        std::fs::read("tests/fixtures/avatar.png")?
    );
    let local = laravel::config().app.base_path.join("storage/app/public").join(&path);
    assert!(!local.exists(), "the file stayed off the instance's own disk");

    let url = format!("{BUCKET_URL}/{path}");
    app.get("/members/ada").await.assert_see(&url);
    app.get("/members").await.assert_see(&url);
    // The API gives the bucket's URL, as PHP's `Storage::url` does, in every resource that has one.
    app.get("/api/v1/members")
        .await
        .assert_json_path("data.0.avatar_url", url.as_str());
    app.get("/api/v1/members/ada")
        .await
        .assert_json_path("data.avatar_url", url.as_str());
    let token = PersonalAccessToken::issue(&ada, "phone").await?;
    app.get("/api/v1/me")
        .token(&token)
        .await
        .assert_json_path("data.avatar_url", url.as_str());

    Ok(())
}

#[laravel::test(app = on_cloud)]
async fn the_storage_route_streams_files_from_the_bucket(app: Application) -> laravel::Result<()> {
    bucket()
        .objects
        .lock()
        .unwrap()
        .insert("avatars/legacy.txt".into(), b"bucket bytes".to_vec());

    app.get("/storage/avatars/legacy.txt")
        .await
        .assert_ok()
        .assert_see("bucket bytes");
    app.get("/storage/avatars/gone.txt")
        .await
        .assert_status(404)
        .assert_see("› code of conduct");

    Ok(())
}

#[laravel::test(app = on_cloud)]
async fn a_missing_avatar_file_falls_back_to_the_initials_without_asking_the_bucket(
    app: Application,
) -> laravel::Result<()> {
    let mut ada = ada().await?;
    update!(ada {
        avatar_path: Some("avatars/missing.png".to_owned())
    })
    .await?;
    let url = format!("{BUCKET_URL}/avatars/missing.png");
    let image = format!(
        r#"<img src="{url}" alt="Ada Lovelace" data-initials="AL" onerror="this.replaceWith(this.dataset.initials)">"#
    );

    app.get("/members/ada").await.assert_ok().assert_see_html(&image);
    app.get("/members").await.assert_ok().assert_see_html(&image);

    assert!(
        !bucket()
            .requested
            .lock()
            .unwrap()
            .iter()
            .any(|key| key == "avatars/missing.png"),
        "rendering a page doesn't check the bucket"
    );
    assert_eq!(
        User::find_or_fail(ada.id).await?.avatar_path.as_deref(),
        Some("avatars/missing.png"),
        "the stored path is left alone"
    );

    Ok(())
}

#[laravel::test]
async fn a_member_without_an_avatar_shows_the_initials_and_no_image(app: Application) -> laravel::Result<()> {
    ada().await?;

    app.get("/members/ada")
        .await
        .assert_ok()
        .assert_see("AL")
        .assert_dont_see("data-initials");

    Ok(())
}

/// The line `storage:probe` printed that starts with `label`.
fn printed<'a>(output: &'a str, label: &str) -> &'a str {
    output
        .lines()
        .find_map(|line| line.strip_prefix(label))
        .unwrap_or_else(|| panic!("`{label}` isn't in {output}"))
}

#[laravel::test(app = on_cloud)]
async fn the_probe_stores_a_png_in_the_bucket_and_deletes_it_again(app: Application) -> laravel::Result<()> {
    let probe = app.command("storage:probe").await;
    probe
        .assert_successful()
        .assert_output_contains("Disk: public (Laravel Cloud bucket)")
        .assert_output_missing("secret");
    let path = printed(probe.output(), "Stored: ");
    assert!(path.starts_with("avatars/probe-") && path.ends_with(".png"), "{path}");
    assert_eq!(printed(probe.output(), "URL: "), format!("{BUCKET_URL}/{path}"));
    let stored = bucket().get(path).expect("the bucket received the file");
    assert_eq!(&stored[..8], b"\x89PNG\r\n\x1a\n");

    bucket()
        .objects
        .lock()
        .unwrap()
        .insert("avatars/member.png".into(), vec![1]);
    app.command("storage:probe --delete avatars/member.png")
        .await
        .assert_failed();
    assert!(
        bucket().get("avatars/member.png").is_some(),
        "a member's avatar isn't a probe's"
    );

    app.command(&format!("storage:probe --delete {path}"))
        .await
        .assert_successful()
        .assert_output_contains(&format!("Deleted: {path}"));
    assert!(bucket().get(path).is_none());

    Ok(())
}

#[laravel::test]
async fn off_cloud_the_probe_uses_the_local_public_disk(app: Application) -> laravel::Result<()> {
    let disk = laravel::storage::fake("public")?;

    let probe = app.command("storage:probe").await;
    probe
        .assert_successful()
        .assert_output_contains("Disk: public (local directory)");
    let path = printed(probe.output(), "Stored: ");
    disk.assert_exists(path).await;
    assert!(printed(probe.output(), "URL: ").ends_with(&format!("/storage/{path}")));

    Ok(())
}
