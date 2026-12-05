use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("monitors", |table| {
            table.id();
            table.string("name");
            table.text("url");
            table.integer("interval_seconds").default(300);
            table.integer("timeout_seconds").default(30);
            table.small_integer("status_code_min").default(200);
            table.small_integer("status_code_max").default(299);
            table.boolean("follow_redirects").default(true);
            table.string("required_keyword").nullable();
            table.string("forbidden_keyword").nullable();
            table.integer("min_body_bytes").nullable();
            table.small_integer("down_confirmations").default(2);
            table.boolean("paused").default(false);
            table.timestamps();
        })
        .await
}
