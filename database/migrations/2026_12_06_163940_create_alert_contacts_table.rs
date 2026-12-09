use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("alert_contacts", |table| {
            table.id();
            table.string("name");
            table.enumeration("kind", ["email", "ntfy"]);
            table.text("target");
            table.boolean("enabled").default(true);
            table.timestamps();
        })
        .await
}
