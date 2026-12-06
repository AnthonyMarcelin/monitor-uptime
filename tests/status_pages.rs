use app::models::{Monitor, StatusPage, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn create_account() -> laravel::Result<User> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await
}

async fn create_monitor(name: &str) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: name,
        url: "https://example.com",
    })
    .await
}

async fn create_page(name: &str, slug: &str) -> laravel::Result<StatusPage> {
    create!(StatusPage { name: name, slug: slug }).await
}

fn page_form(slug: &str, monitor_ids: &[u64]) -> Vec<(String, String)> {
    let mut form = vec![
        ("name".to_string(), "Client Dupont".to_string()),
        ("slug".to_string(), slug.to_string()),
        ("description".to_string(), "Services we run for Dupont".to_string()),
        ("published".to_string(), "true".to_string()),
    ];

    for (index, id) in monitor_ids.iter().enumerate() {
        form.push((format!("monitor_ids[{index}]"), id.to_string()));
    }

    form
}

async fn page_monitor_ids(page_id: u64) -> laravel::Result<Vec<u64>> {
    let page = StatusPage::find_or_fail(page_id).await?;
    let mut ids: Vec<u64> = page
        .monitors()
        .get()
        .await?
        .into_iter()
        .map(|monitor| monitor.id)
        .collect();
    ids.sort();

    Ok(ids)
}

#[laravel::test]
async fn guests_cannot_manage_status_pages(app: Application) -> laravel::Result<()> {
    let page = create_page("Client Dupont", "client-dupont").await?;
    let url = format!("/status-pages/{}", page.id);

    app.get("/status-pages").await.assert_redirect_to("/login");
    app.get("/status-pages/create").await.assert_redirect_to("/login");
    app.post("/status-pages")
        .form(page_form("other", &[]))
        .await
        .assert_redirect_to("/login");
    app.put(&url)
        .form(page_form("other", &[]))
        .await
        .assert_redirect_to("/login");
    app.delete(&url).await.assert_redirect_to("/login");

    assert_eq!(StatusPage::all().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_pages_are_listed_with_their_monitor_count(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;
    let blog = create_monitor("Blog").await?;
    let zeta = create_page("Zeta", "zeta").await?;
    create_page("Alpha", "alpha").await?;
    zeta.monitors().attach([&shop, &blog]).await?;

    app.get("/status-pages")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("status-pages/Index")
        .has_count("pages", 2)
        .equals("pages.0.name", "Alpha")
        .equals("pages.0.monitors_count", 0)
        .equals("pages.1.slug", "zeta")
        .equals("pages.1.monitors_count", 2);

    Ok(())
}

#[laravel::test]
async fn a_page_is_created_with_its_monitors(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;
    create_monitor("Blog").await?;

    app.get("/status-pages/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("status-pages/Create")
        .has_count("monitors", 2);

    app.post("/status-pages")
        .acting_as(&user)
        .form(page_form("client-dupont", &[shop.id]))
        .await
        .assert_redirect_to("/status-pages");

    let page = &StatusPage::all().await?[0];
    assert_eq!(page.slug, "client-dupont");
    assert_eq!(page.description.as_deref(), Some("Services we run for Dupont"));
    assert!(page.published);
    assert_eq!(page_monitor_ids(page.id).await?, vec![shop.id]);

    Ok(())
}

#[laravel::test]
async fn the_address_must_be_a_unique_slug(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    create_page("Taken", "taken").await?;

    for slug in ["Client Dupont", "client_dupont", "-dupont", "dupont-", "taken", ""] {
        app.post("/status-pages")
            .acting_as(&user)
            .from("/status-pages/create")
            .form(page_form(slug, &[]))
            .await
            .assert_redirect_back_with_errors(&["slug"]);
    }

    assert_eq!(StatusPage::all().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn editing_keeps_its_own_address_and_replaces_the_monitors(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;
    let blog = create_monitor("Blog").await?;
    let page = create_page("Old name", "client-dupont").await?;
    page.monitors().attach(&shop).await?;

    app.get(format!("/status-pages/{}/edit", page.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("status-pages/Edit")
        .equals("page.slug", "client-dupont")
        .has_count("monitors", 2)
        .has_count("monitor_ids", 1);

    let form: Vec<(String, String)> = page_form("client-dupont", &[blog.id])
        .into_iter()
        .filter(|(name, _)| name != "published")
        .collect();

    app.put(format!("/status-pages/{}", page.id))
        .acting_as(&user)
        .form(form)
        .await
        .assert_redirect_to("/status-pages");

    let page = StatusPage::find_or_fail(page.id).await?;
    assert_eq!(page.name, "Client Dupont");
    assert!(!page.published);
    assert_eq!(page_monitor_ids(page.id).await?, vec![blog.id]);

    Ok(())
}

#[laravel::test]
async fn deleting_a_page_keeps_its_monitors(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;
    let page = create_page("Client Dupont", "client-dupont").await?;
    page.monitors().attach(&shop).await?;

    app.delete(format!("/status-pages/{}", page.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/status-pages");

    assert!(StatusPage::all().await?.is_empty());
    assert_eq!(Monitor::all().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn deleting_a_monitor_removes_it_from_the_pages(_app: Application) -> laravel::Result<()> {
    let shop = create_monitor("Shop").await?;
    let blog = create_monitor("Blog").await?;
    let page = create_page("Client Dupont", "client-dupont").await?;
    page.monitors().attach([&shop, &blog]).await?;

    shop.delete().await?;

    assert_eq!(page_monitor_ids(page.id).await?, vec![blog.id]);

    Ok(())
}
