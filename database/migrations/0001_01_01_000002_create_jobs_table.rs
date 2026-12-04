//! Mirrors the PHP app's migration of the same name: PHP's queue tables. The Rust app's queue
//! uses `rust_jobs`, `rust_failed_jobs`, `rust_job_batches`, and `rust_job_batch_jobs` instead.
use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("jobs", |table| {
            table.id();
            table.string("queue").index();
            table.long_text("payload");
            table.small_integer("attempts").unsigned();
            table.integer("reserved_at").unsigned().nullable();
            table.integer("available_at").unsigned();
            table.integer("created_at").unsigned();
        })
        .await?;

    tx.schema()
        .create("job_batches", |table| {
            table.string("id").primary();
            table.string("name");
            table.integer("total_jobs");
            table.integer("pending_jobs");
            table.integer("failed_jobs");
            table.long_text("failed_job_ids");
            table.medium_text("options").nullable();
            table.integer("cancelled_at").nullable();
            table.integer("created_at");
            table.integer("finished_at").nullable();
        })
        .await?;

    tx.schema()
        .create("failed_jobs", |table| {
            table.id();
            table.string("uuid").unique();
            table.string("connection");
            table.string("queue");
            table.long_text("payload");
            table.long_text("exception");
            table.timestamp("failed_at").use_current();

            table.index(["connection", "queue", "failed_at"]);
        })
        .await
}
