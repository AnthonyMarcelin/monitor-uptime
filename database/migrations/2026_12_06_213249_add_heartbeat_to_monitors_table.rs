use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("monitors", |table| {
            table.enumeration("kind", ["http", "heartbeat"]).default("http");
            table.text("url").nullable().change();
            table.string("heartbeat_token").length(64).nullable().unique();
            table.integer("grace_seconds").default(300);
        })
        .await
}
