use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("monitors", |table| {
            table
                .enumeration("dns_record_type", ["a", "aaaa", "cname", "mx", "ns", "txt"])
                .nullable();
            table.text("dns_expected").nullable();
        })
        .await?;

    tx.query("alter table monitors drop constraint monitors_kind_check")
        .statement()
        .await?;

    tx.query(
        "alter table monitors add constraint monitors_kind_check check (kind in ('http', 'heartbeat', 'port', 'ping', 'dns'))",
    )
    .statement()
    .await?;

    Ok(())
}
