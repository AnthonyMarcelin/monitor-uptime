use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("monitors", |table| {
            table.string("host").nullable();
            table.integer("port").nullable();
        })
        .await?;

    tx.query("alter table monitors drop constraint monitors_kind_check")
        .statement()
        .await?;

    tx.query("alter table monitors add constraint monitors_kind_check check (kind in ('http', 'heartbeat', 'port'))")
        .statement()
        .await?;

    Ok(())
}
