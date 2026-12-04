//! Additive: the Rust app's session table. PHP's `sessions` table stores `last_activity` as a Unix
//! time and a PHP-serialized payload, which the Rust session driver can't share, so the Rust app
//! keeps its sessions here (`SESSION_TABLE` defaults to `rust_sessions` in src/config/drivers.rs).
use laravel::db::{AnyTransaction, Driver};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rust_sessions", |table| {
            table.string("id").primary();
            table.big_integer("user_id").nullable().index();
            table.string("ip_address").length(45).nullable();
            table.text("user_agent").nullable();
            table.long_text("payload");
            table.timestamp("last_activity").index();
        })
        .await?;

    // PostgreSQL connections run in America/New_York, as the PHP app's times are (see
    // src/config/database.rs), so the driver's instants are `timestamptz` to read back as written.
    if tx.driver() == Driver::Postgres {
        tx.query("ALTER TABLE rust_sessions ALTER COLUMN last_activity TYPE timestamp(0) with time zone").unprepared().await?;
    }
    Ok(())
}
