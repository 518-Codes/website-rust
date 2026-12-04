use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("meetup_schedule_items", |table| {
            table.id();
            table.foreign_id("meetup_id").constrained().cascade_on_delete();
            table.string("time").length(10);
            table.string("title");
            table.string("note").nullable();
            table.small_integer("order").unsigned().default(0);
            table.timestamps();
        })
        .await
}
