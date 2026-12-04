use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("experiences", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("title");
            table.string("company");
            table.small_integer("start_year").unsigned();
            table.small_integer("end_year").unsigned().nullable();
            table.text("description").nullable();
            table.timestamps();
        })
        .await
}
