use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("checks", |table| {
            table.id();
            table.foreign_id("monitor_id").constrained().cascade_on_delete();
            table.timestamp("checked_at");
            table.boolean("up");
            table.small_integer("status_code").nullable();
            table.integer("latency_ms").nullable();
            table.text("error").nullable();

            table.index(["monitor_id", "checked_at"]);
        })
        .await
}
