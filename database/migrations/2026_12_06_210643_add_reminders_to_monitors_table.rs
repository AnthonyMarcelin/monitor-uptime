use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("monitors", |table| {
            table.small_integer("ssl_reminded_days").nullable();
            table.small_integer("domain_reminded_days").nullable();
        })
        .await
}
