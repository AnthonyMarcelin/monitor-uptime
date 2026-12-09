use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("alter table monitors drop constraint monitors_kind_check")
        .statement()
        .await?;

    tx.query(
        "alter table monitors add constraint monitors_kind_check check (kind in ('http', 'heartbeat', 'port', 'ping'))",
    )
    .statement()
    .await?;

    Ok(())
}
