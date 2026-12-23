//! Additive: the ski trip page's go/no-go status, and its sign-ups. Only the Rust app uses these
//! tables. They're separate from `meetups` and `rsvps`, whose one date drives the reminder emails.
use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rust_ski_trips", |table| {
            table.id();
            table.string("slug").unique();
            table.string("status").length(16);
            table.string("banner_message").length(500).nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("rust_ski_trip_signups", |table| {
            table.id();
            table.foreign_id("ski_trip_id").references("rust_ski_trips").cascade_on_delete();
            table.string("name").length(100);
            table.string("email");
            table.string("phone").length(30).nullable();
            table.string("discord_handle").length(100).nullable();
            table.string("community").length(16).nullable();
            table.boolean("attends_primary");
            table.boolean("attends_backup");
            table.string("tier").length(16);
            table.string("lesson_slot").length(16).nullable();
            table.string("carpool_role").length(16);
            table.integer("carpool_seats").nullable();
            table.boolean("carries_gear").default(false);
            table.string("departure_area").length(100).nullable();
            table.string("notes").length(500).nullable();
            table.timestamps();

            table.unique(["ski_trip_id", "email"]);
        })
        .await
}
