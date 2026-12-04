//! Additive: the Rust app's `database` queue, failed jobs, and batches. PHP's `jobs`,
//! `failed_jobs`, and `job_batches` have different columns (Unix times, `uuid`, `exception`), and
//! a PHP worker must never pick up a Rust job, so the Rust queue keeps its own tables.
use laravel::db::{AnyTransaction, Driver};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rust_jobs", |table| {
            table.id();
            table.string("queue");
            table.long_text("payload");
            table.integer("attempts").default(0);
            table.timestamp("reserved_at").nullable();
            table.timestamp("available_at");
            table.timestamp("created_at");

            table.index(["queue", "id"]);
        })
        .await?;

    tx.schema()
        .create("rust_failed_jobs", |table| {
            table.id();
            table.string("job_id").length(36).unique();
            table.string("connection");
            table.string("queue");
            table.long_text("payload");
            table.long_text("error");
            table.timestamp("failed_at");

            table.index(["connection", "queue", "failed_at"]);
        })
        .await?;

    tx.schema()
        .create("rust_job_batches", |table| {
            table.string("id").length(36).primary();
            table.string("name").nullable();
            table.integer("total_jobs");
            table.integer("pending_jobs");
            table.integer("failed_jobs");
            table.long_text("options");
            table.timestamp("created_at");
            table.timestamp("cancelled_at").nullable();
            table.timestamp("finished_at").nullable();
        })
        .await?;

    tx.schema()
        .create("rust_job_batch_jobs", |table| {
            table.string("batch_id").length(36);
            table.string("job_id").length(36);
            table.string("status").length(16);

            table.primary(["batch_id", "job_id"]);
        })
        .await?;

    // PostgreSQL connections run in America/New_York, as the PHP app's times are (see
    // src/config/database.rs), so the driver's instants are `timestamptz` to read back as written.
    if tx.driver() == Driver::Postgres {
        tx.query("ALTER TABLE rust_jobs ALTER COLUMN reserved_at TYPE timestamp(0) with time zone, ALTER COLUMN available_at TYPE timestamp(0) with time zone, ALTER COLUMN created_at TYPE timestamp(0) with time zone").unprepared().await?;
        tx.query("ALTER TABLE rust_failed_jobs ALTER COLUMN failed_at TYPE timestamp(0) with time zone").unprepared().await?;
        tx.query("ALTER TABLE rust_job_batches ALTER COLUMN created_at TYPE timestamp(0) with time zone, ALTER COLUMN cancelled_at TYPE timestamp(0) with time zone, ALTER COLUMN finished_at TYPE timestamp(0) with time zone").unprepared().await?;
    }
    Ok(())
}
