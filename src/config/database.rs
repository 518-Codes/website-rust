use laravel::config::database::{ConnectionConfig, Database, Source};
use laravel::config::{self, Env};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

/// The connection comes from `DB_CONNECTION` and `DATABASE_URL`: `postgres://...` in production
/// (Laravel Cloud), or `sqlite://...` for local development, as the PHP app's local dev uses.
///
/// Laravel Cloud sets `DATABASE_URL` for a Laravel Rust app. The PHP app's environment gets
/// `DB_HOST`, `DB_USERNAME`, `DB_PASSWORD`, and `DB_DATABASE` instead, and Laravel Rust reads only
/// `DATABASE_URL`, so without one the connection is built from those variables.
///
/// The connections keep whole seconds (`DB_TIME_PRECISION=0`), as the PHP app's `timestamp(0)`
/// columns on PostgreSQL and its `datetime` text on SQLite hold, so a time the Rust app writes
/// compares equal to one the PHP app wrote for the same second.
///
/// PostgreSQL connections also run in the PHP app's time zone (`SET TIME ZONE`). Laravel stamps
/// `created_at` and `updated_at`, and binds every `Timestamp`, as `timestamptz`, which PostgreSQL
/// stores in a `timestamp` column as the session's wall-clock time: New York time, as the PHP app
/// writes it, rather than UTC. The Rust drivers' own `rust_*` tables use `timestamptz`, so they
/// read back the same instant in any session time zone.
#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);
    if env.get::<String>("DATABASE_URL").is_none()
        && let Some(url) = url_from_parts(env)
    {
        let name = database.default.clone();
        database.add_connection(name, ConnectionConfig::new(url)).apply_env(env);
    }
    let precision = env.get("DB_TIME_PRECISION").unwrap_or(0);

    for connection in database.connections.values_mut() {
        connection.time_precision = precision;
        let postgres = match &connection.source {
            Source::Url(url) => url.starts_with("postgres:") || url.starts_with("postgresql:"),
            Source::Postgres(_) => true,
            _ => false,
        };
        if postgres {
            *connection = connection.clone().initialize("SET TIME ZONE 'America/New_York'");
        }
    }

    database
}

/// `DB_URL`, or a PostgreSQL URL from `DB_HOST`, `DB_PORT`, `DB_DATABASE`, `DB_USERNAME`, and
/// `DB_PASSWORD`, with each credential percent-encoded.
fn url_from_parts(env: &Env) -> Option<String> {
    if let Some(url) = env.get::<String>("DB_URL") {
        return Some(url);
    }

    let host = env.get::<String>("DB_HOST")?;
    let encode = |value: String| utf8_percent_encode(&value, NON_ALPHANUMERIC).to_string();
    let username = encode(env.get("DB_USERNAME").unwrap_or_else(|| "postgres".into()));
    let password = env
        .get::<String>("DB_PASSWORD")
        .map(encode)
        .map(|password| format!(":{password}"));
    let port = env.get::<u16>("DB_PORT").unwrap_or(5432);
    let database = encode(env.get("DB_DATABASE").unwrap_or_else(|| "laravel".into()));

    Some(format!(
        "postgres://{username}{}@{host}:{port}/{database}",
        password.unwrap_or_default()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_db_variables_become_a_url_with_encoded_credentials() {
        let env = Env::from_iter([
            ("DB_HOST", "ep-quiet-sun-123456.us-east-2.pg.laravel.cloud"),
            ("DB_USERNAME", "laravel user"),
            ("DB_PASSWORD", "p@ss/w:rd+1"),
            ("DB_DATABASE", "main"),
        ]);

        assert_eq!(
            url_from_parts(&env).as_deref(),
            Some(
                "postgres://laravel%20user:p%40ss%2Fw%3Ard%2B1@ep-quiet-sun-123456.us-east-2.pg.laravel.cloud:5432/main"
            )
        );
    }

    #[test]
    fn no_host_means_no_url() {
        assert_eq!(url_from_parts(&Env::from_iter([("DB_USERNAME", "app")])), None);
    }

    #[test]
    fn db_url_wins_over_the_parts() {
        let env = Env::from_iter([("DB_URL", "postgres://a@b/c"), ("DB_HOST", "other")]);

        assert_eq!(url_from_parts(&env).as_deref(), Some("postgres://a@b/c"));
    }
}
