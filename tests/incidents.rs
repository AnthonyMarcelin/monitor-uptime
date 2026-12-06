use app::jobs::CheckMonitor;
use app::models::{Check, Incident, Monitor, MonitorStatus};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn create_monitor(down_confirmations: i16) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Example",
        url: "https://example.com",
        down_confirmations: down_confirmations,
    })
    .await
}

async fn run_check(app: &Application, id: u64) -> laravel::Result<Monitor> {
    let monitor = Monitor::find_or_fail(id).await?;
    app.job(CheckMonitor { monitor }).await.assert_succeeded();
    Monitor::find_or_fail(id).await
}

async fn incidents_of(monitor: &Monitor) -> laravel::Result<Vec<Incident>> {
    Incident::query()
        .filter(Incident::monitor_id.eq(monitor.id))
        .order_by(Incident::id)
        .get()
        .await
}

#[laravel::test]
async fn a_confirmed_down_opens_an_incident_at_the_first_failure(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "example.com",
        client::sequence().push(200).push(503).push(client::failed_connection()),
    );
    let monitor = create_monitor(2).await?;

    run_check(&app, monitor.id).await?;
    run_check(&app, monitor.id).await?;
    let monitor = run_check(&app, monitor.id).await?;

    let checks = Check::query().order_by(Check::id).get().await?;
    let first_failure = &checks[1];

    let incidents = incidents_of(&monitor).await?;
    assert_eq!(incidents.len(), 1);
    assert_eq!(incidents[0].started_at, first_failure.checked_at);
    assert_eq!(incidents[0].cause.as_deref(), Some("Status 503 is outside 200-299"));
    assert_eq!(incidents[0].resolved_at, None);
    assert_eq!(monitor.status, Some(MonitorStatus::Down));
    assert_eq!(monitor.status_changed_at, Some(first_failure.checked_at));

    Ok(())
}

#[laravel::test]
async fn a_single_failure_opens_no_incident(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", client::sequence().push(200).push(500).push(200));
    let monitor = create_monitor(2).await?;

    run_check(&app, monitor.id).await?;
    run_check(&app, monitor.id).await?;
    let monitor = run_check(&app, monitor.id).await?;

    assert!(incidents_of(&monitor).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_lasting_down_keeps_a_single_incident(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", 500);
    let monitor = create_monitor(1).await?;

    run_check(&app, monitor.id).await?;
    run_check(&app, monitor.id).await?;
    let monitor = run_check(&app, monitor.id).await?;

    assert_eq!(incidents_of(&monitor).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn coming_back_up_resolves_the_incident(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", client::sequence().push(500).push(200));
    let monitor = create_monitor(1).await?;

    run_check(&app, monitor.id).await?;
    let monitor = run_check(&app, monitor.id).await?;

    let incidents = incidents_of(&monitor).await?;
    assert_eq!(incidents.len(), 1);
    let resolved_at = incidents[0].resolved_at.expect("the incident is resolved");
    assert!(resolved_at > incidents[0].started_at);
    assert_eq!(monitor.status, Some(MonitorStatus::Up));
    assert_eq!(monitor.status_changed_at, Some(resolved_at));

    Ok(())
}

#[laravel::test]
async fn each_down_period_gets_its_own_incident(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", client::sequence().push(500).push(200).push(503));
    let monitor = create_monitor(1).await?;

    run_check(&app, monitor.id).await?;
    run_check(&app, monitor.id).await?;
    let monitor = run_check(&app, monitor.id).await?;

    let incidents = incidents_of(&monitor).await?;
    assert_eq!(incidents.len(), 2);
    assert!(incidents[0].resolved_at.is_some());
    assert_eq!(incidents[1].resolved_at, None);
    assert_eq!(incidents[1].cause.as_deref(), Some("Status 503 is outside 200-299"));

    Ok(())
}

#[laravel::test]
async fn a_first_check_that_confirms_down_opens_an_incident(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", 500);
    let monitor = create_monitor(1).await?;

    let monitor = run_check(&app, monitor.id).await?;

    assert_eq!(monitor.status, Some(MonitorStatus::Down));
    assert_eq!(incidents_of(&monitor).await?.len(), 1);

    Ok(())
}
