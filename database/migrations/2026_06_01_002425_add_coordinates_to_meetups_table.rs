use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("meetups", |table| {
            table.decimal("latitude", 10, 7).nullable().after("location");
            table.decimal("longitude", 10, 7).nullable().after("latitude");
        })
        .await
}
