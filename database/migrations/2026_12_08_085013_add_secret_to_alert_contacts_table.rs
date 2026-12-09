use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("alert_contacts", |table| {
            table.string("secret").nullable();
        })
        .await?;

    tx.query(
        "update alert_contacts set secret = replace(gen_random_uuid()::text || gen_random_uuid()::text, '-', '') where kind = 'webhook'",
    )
    .statement()
    .await?;

    Ok(())
}
