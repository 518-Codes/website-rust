use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("skills", |table| {
            table.id();
            table.string("name").unique();
            table.string("slug").unique();
            table.timestamps();
        })
        .await
}
