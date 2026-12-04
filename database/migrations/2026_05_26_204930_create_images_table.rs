use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("images", |table| {
            table.id();
            table.morphs("imageable");
            table.string("path");
            table.string("alt").nullable();
            table.integer("order").unsigned().default(0);
            table.timestamps();
        })
        .await
}
