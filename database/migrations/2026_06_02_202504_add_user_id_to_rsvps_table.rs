use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("rsvps", |table| {
            table
                .foreign_id("user_id")
                .nullable()
                .after("meetup_id")
                .constrained()
                .null_on_delete();
        })
        .await
}
