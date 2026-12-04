use laravel::config::database::{Database, Source};
use laravel::config::{self, Env};

/// The connection comes from `DB_CONNECTION` and `DATABASE_URL`: `postgres://...` in production
/// (Laravel Cloud), or `sqlite://...` for local development, as the PHP app's local dev uses.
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
