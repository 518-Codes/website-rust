//! Additive: the Rust app's `database` cache store. PHP's `cache` and `cache_locks` tables store
//! expirations as Unix times and PHP-serialized values, so the Rust cache keeps its own tables.
use laravel::db::{AnyTransaction, Driver};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rust_cache", |table| {
            table.string("key").primary();
            table.medium_text("value");
            table.timestamp("expiration").index();
        })
        .await?;

    tx.schema()
        .create("rust_cache_locks", |table| {
            table.string("key").primary();
            table.string("owner");
            table.timestamp("expiration").index();
        })
        .await?;

    // PostgreSQL connections run in America/New_York, as the PHP app's times are (see
    // src/config/database.rs), so the driver's instants are `timestamptz` to read back as written.
    if tx.driver() == Driver::Postgres {
        tx.query("ALTER TABLE rust_cache ALTER COLUMN expiration TYPE timestamp(0) with time zone").unprepared().await?;
        tx.query("ALTER TABLE rust_cache_locks ALTER COLUMN expiration TYPE timestamp(0) with time zone").unprepared().await?;
    }
    Ok(())
}
