//! Additive: the uploads the app has signed a URL for and not yet seen used. A browser sends photos
//! straight to the bucket, so this is how the app knows which keys it issued, to whom, and for what.
use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rust_pending_uploads", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("kind").length(24);
            table.string("path").unique();
            table.string("content_type").length(32);
            table.timestamp("expires_at");
            table.timestamp("created_at");

            table.index(["expires_at"]);
        })
        .await
}
