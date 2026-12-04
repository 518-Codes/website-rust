use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("meetups", |table| {
            table.id();
            table.string("title");
            table.string("slug").unique();
            table.long_text("description");
            table.string("location");
            table.date_time("starts_at");
            table.date_time("ends_at").nullable();
            table.string("status").default("draft");
            table.timestamps();
        })
        .await
}
