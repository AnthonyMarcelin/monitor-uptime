use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("api_keys", |table| {
            table.boolean("can_write").default(false);
        })
        .await
}
