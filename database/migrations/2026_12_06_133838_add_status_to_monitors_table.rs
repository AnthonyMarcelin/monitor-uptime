use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("monitors", |table| {
            table.enumeration("status", ["up", "down"]).nullable();
            table.small_integer("failure_streak").default(0);
            table.timestamp("status_changed_at").nullable();
        })
        .await
}
