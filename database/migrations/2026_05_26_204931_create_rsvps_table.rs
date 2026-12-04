use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("rsvps", |table| {
            table.id();
            table.foreign_id("meetup_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("email");
            table.timestamps();

            table.unique(["meetup_id", "email"]);
        })
        .await
}
