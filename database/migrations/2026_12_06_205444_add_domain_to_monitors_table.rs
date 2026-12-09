use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("monitors", |table| {
            table.boolean("check_domain").default(true);
            table.timestamp("domain_expires_at").nullable();
            table.text("domain_error").nullable();
            table.timestamp("domain_checked_at").nullable();
        })
        .await
}
