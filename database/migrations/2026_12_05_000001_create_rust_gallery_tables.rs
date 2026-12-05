//! Additive: the photo gallery's albums and photos. Only the Rust app uses these tables. Their keys
//! point at `meetups` but add no constraint to it, so the PHP app's tables are unchanged, and a
//! meetup the PHP app deletes just unlinks its photos.
use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rust_gallery_albums", |table| {
            table.id();
            table.string("title").length(150);
            table.string("slug").unique();
            table.text("description").nullable();
            table.foreign_id("meetup_id").nullable().references("meetups").null_on_delete();
            table.integer("sort_order").default(0);
            table.boolean("published").default(false);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("rust_gallery_photos", |table| {
            table.id();
            table
                .foreign_id("album_id")
                .nullable()
                .references("rust_gallery_albums")
                .null_on_delete();
            table.foreign_id("meetup_id").nullable().references("meetups").null_on_delete();
            table.string("path");
            table.string("thumbnail_path");
            table.integer("width").default(0);
            table.integer("height").default(0);
            table.string("alt");
            table.string("caption").length(500).nullable();
            table.date("taken_on").nullable();
            table.integer("sort_order").default(0);
            table.boolean("published").default(false);
            table.timestamps();

            table.index(["published", "album_id", "sort_order"]);
        })
        .await?;

    tx.schema()
        .alter("rust_gallery_albums", |table| {
            table
                .foreign_id("cover_photo_id")
                .nullable()
                .references("rust_gallery_photos")
                .null_on_delete();
        })
        .await
}
