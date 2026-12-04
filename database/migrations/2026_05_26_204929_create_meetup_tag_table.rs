use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("meetup_tag", |table| {
            table.foreign_id("meetup_id").constrained().cascade_on_delete();
            table.foreign_id("tag_id").constrained().cascade_on_delete();
            table.primary(["meetup_id", "tag_id"]);
        })
        .await
}
