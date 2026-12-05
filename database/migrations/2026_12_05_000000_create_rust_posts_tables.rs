//! Additive: the Posts forum. Only the Rust app uses these tables. Their foreign keys point at
//! `users` but add no constraint to it, so the PHP app's tables are unchanged.
use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rust_posts", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("title").length(150);
            table.string("subtitle").length(200).nullable();
            table.string("slug").unique();
            table.text("body");
            table.string("excerpt").length(300).default("");
            table.string("cover_image_path").nullable();
            table.integer("reading_minutes").default(1);
            table.string("status").length(16).default("draft");
            table.timestamp("published_at").nullable();
            table.timestamp("hidden_at").nullable();
            table.timestamps();

            table.index(["status", "published_at"]);
        })
        .await?;

    tx.schema()
        .create("rust_post_tags", |table| {
            table.id();
            table.string("name").length(30);
            table.string("slug").length(30).unique();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("rust_post_post_tag", |table| {
            table.foreign_id("post_id").references("rust_posts").cascade_on_delete();
            table.foreign_id("post_tag_id").references("rust_post_tags").cascade_on_delete();
            table.primary(["post_id", "post_tag_id"]);
        })
        .await?;

    tx.schema()
        .create("rust_post_comments", |table| {
            table.id();
            table.foreign_id("post_id").references("rust_posts").cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("parent_id").nullable().references("rust_post_comments").cascade_on_delete();
            table.text("body");
            table.timestamp("edited_at").nullable();
            table.timestamp("hidden_at").nullable();
            table.timestamp("deleted_at").nullable();
            table.timestamps();

            table.index(["post_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("rust_post_reactions", |table| {
            table.id();
            table.foreign_id("post_id").references("rust_posts").cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("kind").length(16);
            table.timestamp("created_at");

            table.unique(["post_id", "user_id", "kind"]);
        })
        .await?;

    tx.schema()
        .create("rust_reports", |table| {
            table.id();
            table.foreign_id("reporter_id").references("users").cascade_on_delete();
            table.string("reportable_type").length(16);
            table.big_integer("reportable_id");
            table.string("reason").length(16);
            table.text("details").nullable();
            table.timestamp("resolved_at").nullable();
            table.foreign_id("resolved_by").nullable().references("users").null_on_delete();
            table.string("resolution").length(16).nullable();
            table.timestamps();

            table.unique(["reporter_id", "reportable_type", "reportable_id"]);
            table.index(["reportable_type", "reportable_id"]);
        })
        .await?;

    // Members who turned off comment emails. Not a key in `users.notification_preferences`,
    // because the PHP cast rewrites that JSON with only its own four keys.
    tx.schema()
        .create("rust_comment_email_opt_outs", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.timestamp("created_at");
        })
        .await
}
