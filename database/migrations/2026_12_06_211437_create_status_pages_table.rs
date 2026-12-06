use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("status_pages", |table| {
            table.id();
            table.string("name");
            table.string("slug").unique();
            table.text("description").nullable();
            table.boolean("published").default(true);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("monitor_status_page", |table| {
            table.foreign_id("monitor_id").constrained().cascade_on_delete();
            table.foreign_id("status_page_id").constrained().cascade_on_delete();

            table.unique(["monitor_id", "status_page_id"]);
        })
        .await
}
