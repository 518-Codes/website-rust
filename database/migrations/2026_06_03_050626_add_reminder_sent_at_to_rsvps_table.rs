use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("rsvps", |table| {
            table.after("email", |table| {
                table.timestamp("reminder_24h_sent_at").nullable();
                table.timestamp("reminder_1h_sent_at").nullable();
            });
        })
        .await
}
