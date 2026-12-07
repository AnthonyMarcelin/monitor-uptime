use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("monitors", |table| {
            table.timestamp("first_checked_at").nullable();
        })
        .await?;

    tx.query(
        "update monitors set first_checked_at = (select min(checked_at) from checks where checks.monitor_id = monitors.id)",
    )
    .statement()
    .await?;

    tx.schema()
        .alter("checks", |table| {
            table.index(["checked_at"]);
        })
        .await?;

    Ok(())
}
