use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("alert_contact_monitor", |table| {
            table.foreign_id("alert_contact_id").constrained().cascade_on_delete();
            table.foreign_id("monitor_id").constrained().cascade_on_delete();

            table.unique(["alert_contact_id", "monitor_id"]);
        })
        .await?;

    tx.query(
        "insert into alert_contact_monitor (alert_contact_id, monitor_id) \
         select alert_contacts.id, monitors.id from alert_contacts cross join monitors",
    )
    .statement()
    .await?;

    Ok(())
}
