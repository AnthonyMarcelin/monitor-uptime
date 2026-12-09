use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("monitors", |table| {
            table.boolean("check_ssl").default(true);
            table.timestamp("ssl_expires_at").nullable();
            table.text("ssl_error").nullable();
            table.timestamp("ssl_checked_at").nullable();
        })
        .await
}
