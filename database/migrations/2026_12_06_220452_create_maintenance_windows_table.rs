use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("maintenance_windows", |table| {
            table.id();
            table.string("name");
            table.enumeration("kind", ["once", "daily", "weekly", "monthly"]);
            table.string("timezone");
            table.date("start_date").nullable();
            table.time("start_time");
            table.integer("duration_minutes");
            table.small_integer("weekdays").default(0);
            table.small_integer("day_of_month").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("maintenance_window_monitor", |table| {
            table.foreign_id("maintenance_window_id").constrained().cascade_on_delete();
            table.foreign_id("monitor_id").constrained().cascade_on_delete();

            table.unique(["maintenance_window_id", "monitor_id"]);
        })
        .await
}
