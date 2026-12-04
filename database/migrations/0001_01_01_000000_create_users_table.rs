//! Mirrors the PHP app's migration of the same name. Never edit a migration in this directory that
//! has a PHP counterpart: production recorded it as run, so a change would never reach it.
use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.id();
            table.string("name");
            table.string("email").unique();
            table.timestamp("email_verified_at").nullable();
            table.string("password");
            table.remember_token();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("password_reset_tokens", |table| {
            table.string("email").primary();
            table.string("token");
            table.timestamp("created_at").nullable();
        })
        .await?;

    // PHP's session table, with `last_activity` as a Unix time. The Rust app's sessions live in
    // `rust_sessions` (see 2026_12_04_000000_create_rust_framework_tables).
    tx.schema()
        .create("sessions", |table| {
            table.string("id").primary();
            table.foreign_id("user_id").nullable().index();
            table.string("ip_address").length(45).nullable();
            table.text("user_agent").nullable();
            table.long_text("payload");
            table.integer("last_activity").index();
        })
        .await
}
