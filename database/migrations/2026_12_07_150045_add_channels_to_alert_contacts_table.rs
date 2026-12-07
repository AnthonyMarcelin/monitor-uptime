use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("alter table alert_contacts drop constraint alert_contacts_kind_check")
        .statement()
        .await?;

    tx.query(
        "alter table alert_contacts add constraint alert_contacts_kind_check check (kind in ('email', 'ntfy', 'slack', 'discord', 'telegram', 'webhook'))",
    )
    .statement()
    .await?;

    Ok(())
}
