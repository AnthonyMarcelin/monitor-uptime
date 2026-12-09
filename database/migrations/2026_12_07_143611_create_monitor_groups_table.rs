use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("monitor_groups", |table| {
            table.id();
            table.string("name").unique();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .alter("monitors", |table| {
            table
                .foreign_id("group_id")
                .nullable()
                .references("monitor_groups")
                .null_on_delete();
        })
        .await
}
