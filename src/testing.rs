use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}

/// An application on a database the PHP app created, for the compatibility tests in
/// tests/compat.rs. Unlike [`configure`], it never rebuilds the database: it runs against the
/// copy of the fixture that scripts/compat/test.sh restores and names in `COMPAT_DATABASE_URL`.
/// Bcrypt keeps the production cost of 12, so logging in doesn't rehash the PHP app's hashes.
pub fn compat() -> ApplicationBuilder {
    let url = std::env::var("COMPAT_DATABASE_URL").unwrap_or_default();
    let connection = match url.split(':').next() {
        Some("sqlite") => "sqlite",
        _ => "postgres",
    };

    crate::configure().for_testing(env!("CARGO_MANIFEST_DIR")).with_envs([
        ("APP_ENV", "testing"),
        ("APP_DEBUG", "true"),
        ("BCRYPT_ROUNDS", "12"),
        ("CACHE_STORE", "memory"),
        ("INERTIA_SSR", "false"),
        ("MAIL_MAILER", "log"),
        ("OTEL_SDK_DISABLED", "true"),
        ("QUEUE_CONNECTION", "sync"),
        ("SESSION_DRIVER", "memory"),
        ("DB_CONNECTION", connection),
        ("DATABASE_URL", url.as_str()),
    ])
}
