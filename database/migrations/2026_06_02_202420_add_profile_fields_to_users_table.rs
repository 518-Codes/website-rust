use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.after("name", |table| {
                table.string("username").unique().nullable();
                table.boolean("is_admin").default(false);
                table.string("headline").nullable();
                table.text("bio").nullable();
                table.string("company").nullable();
                table.string("avatar_path").nullable();
                table.string("website_url").nullable();
                table.string("github_url").nullable();
                table.string("twitter_url").nullable();
                table.string("linkedin_url").nullable();
            });
        })
        .await
}
