use app::models::{Check, Incident, Monitor, MonitorStatus, StatusPage, User};
use app::public_status::{Overall, PublicStatus, overall};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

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

async fn create_watched(name: &str, status: Option<MonitorStatus>) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: name,
        url: "https://secret-backend.internal/health",
        status: status,
        ssl_error: Some("Secret certificate failure"),
    })
    .await
}

async fn published_page(monitors: &[&Monitor]) -> laravel::Result<StatusPage> {
    let page = create!(StatusPage {
        name: "Client Dupont",
        slug: "client-dupont",
        description: Some("Services we run for Dupont"),
        published: true,
    })
    .await?;
    let ids: Vec<u64> = monitors.iter().map(|monitor| monitor.id).collect();
    page.monitors().sync(&ids).await?;

    Ok(page)
}

#[laravel::test]
async fn guests_see_a_published_page(app: Application) -> laravel::Result<()> {
    let shop = create_watched("Shop", Some(MonitorStatus::Up)).await?;
    published_page(&[&shop]).await?;

    app.get("/status/client-dupont")
        .await
        .assert_ok()
        .assert_inertia()
        .component("status-pages/Public")
        .equals("page.name", "Client Dupont")
        .equals("page.description", "Services we run for Dupont")
        .equals("overall", "operational")
        .has_count("monitors", 1)
        .equals("monitors.0.name", "Shop")
        .equals("monitors.0.status", "up")
        .has_count("monitors.0.bars", 90);

    Ok(())
}

#[laravel::test]
async fn hidden_and_unknown_pages_are_not_found(app: Application) -> laravel::Result<()> {
    create!(StatusPage {
        name: "Hidden",
        slug: "hidden",
        published: false,
    })
    .await?;

    app.get("/status/hidden").await.assert_not_found();
    app.get("/status/nobody").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn only_the_selected_monitors_are_shown(app: Application) -> laravel::Result<()> {
    let shop = create_watched("Shop", Some(MonitorStatus::Up)).await?;
    let api = create_watched("API", Some(MonitorStatus::Up)).await?;
    create_watched("Internal admin", Some(MonitorStatus::Down)).await?;
    published_page(&[&shop, &api]).await?;

    app.get("/status/client-dupont")
        .await
        .assert_inertia()
        .has_count("monitors", 2)
        .equals("monitors.0.name", "API")
        .equals("monitors.1.name", "Shop")
        .equals("overall", "operational");

    Ok(())
}

#[laravel::test]
async fn private_monitor_details_never_reach_the_page(app: Application) -> laravel::Result<()> {
    let shop = create_watched("Shop", Some(MonitorStatus::Down)).await?;
    published_page(&[&shop]).await?;
    create!(Incident {
        monitor_id: shop.id,
        started_at: Timestamp::now() - 2.hours(),
        cause: Some("Secret stack trace"),
    })
    .await?;

    app.get("/status/client-dupont")
        .await
        .assert_dont_see("secret-backend.internal")
        .assert_dont_see("Secret certificate failure")
        .assert_dont_see("Secret stack trace")
        .assert_inertia()
        .missing("monitors.0.url")
        .missing("monitors.0.id")
        .missing("incidents.0.cause");

    Ok(())
}

#[laravel::test]
async fn recent_incidents_are_listed_with_their_monitor(app: Application) -> laravel::Result<()> {
    let shop = create_watched("Shop", Some(MonitorStatus::Up)).await?;
    let other = create_watched("Internal admin", Some(MonitorStatus::Up)).await?;
    published_page(&[&shop]).await?;
    let now = Timestamp::now();
    create!(Check {
        monitor_id: shop.id,
        checked_at: now - (40 * 24).hours(),
        up: true,
    })
    .await?;

    for (monitor, started_at) in [
        (&shop, now - 3.hours()),
        (&shop, now - (45 * 24).hours()),
        (&other, now - 1.hours()),
    ] {
        create!(Incident {
            monitor_id: monitor.id,
            started_at: started_at,
            resolved_at: Some(started_at + 30.minutes()),
            cause: Some("Status 503"),
        })
        .await?;
    }

    app.get("/status/client-dupont")
        .await
        .assert_inertia()
        .has_count("incidents", 1)
        .equals("incidents.0.monitor", "Shop")
        .has("incidents.0.started_at")
        .has("incidents.0.resolved_at")
        .equals("monitors.0.bars.89.status", "down");

    Ok(())
}

#[laravel::test]
async fn the_banner_reflects_the_monitor_statuses(app: Application) -> laravel::Result<()> {
    let shop = create_watched("Shop", Some(MonitorStatus::Up)).await?;
    let api = create_watched("API", Some(MonitorStatus::Down)).await?;
    published_page(&[&shop, &api]).await?;

    app.get("/status/client-dupont")
        .await
        .assert_inertia()
        .equals("overall", "partial_outage");

    Ok(())
}

#[test]
fn overall_ignores_paused_and_pending_monitors() {
    use PublicStatus::*;

    assert_eq!(overall(&[]), Overall::Operational);
    assert_eq!(overall(&[Up, Paused, Pending]), Overall::Operational);
    assert_eq!(overall(&[Up, Down]), Overall::PartialOutage);
    assert_eq!(overall(&[Down, Paused, Pending]), Overall::MajorOutage);
    assert_eq!(overall(&[Down, Down]), Overall::MajorOutage);
}
