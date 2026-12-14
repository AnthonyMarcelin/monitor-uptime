use app::models::{AlertContact, AlertKind, ApiKey, Check, Incident, Monitor, MonitorStatus, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

const TOKEN: &str = "mu_mcp_test";
const WRITE_TOKEN: &str = "mu_mcp_write";

async fn create_key() -> laravel::Result<()> {
    let user = create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await?;
    create!(ApiKey {
        user_id: user.id,
        name: "Claude",
        token_hash: ApiKey::hash(TOKEN),
    })
    .await?;
    create!(ApiKey {
        user_id: user.id,
        name: "Claude with changes",
        token_hash: ApiKey::hash(WRITE_TOKEN),
        can_write: true,
    })
    .await?;

    Ok(())
}

async fn contact(name: &str, enabled: bool) -> laravel::Result<AlertContact> {
    create!(AlertContact {
        name: name,
        kind: AlertKind::Email,
        target: "anthony@example.com",
        enabled: enabled,
    })
    .await
}

async fn create_down_shop() -> laravel::Result<Monitor> {
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://shop.example.com",
        status: Some(MonitorStatus::Down),
        repository: "AnthonyMarcelin/shop",
        agent_notes: "Logs in Sentry.",
    })
    .await?;
    create!(Check {
        monitor_id: monitor.id,
        checked_at: Timestamp::now(),
        up: false,
        status_code: Some(502),
        latency_ms: Some(40),
        error: "Status 502 is outside 200-299",
    })
    .await?;
    create!(Incident {
        monitor_id: monitor.id,
        started_at: Timestamp::now() - 10.minutes(),
        cause: "Status 502 is outside 200-299",
    })
    .await?;

    Ok(monitor)
}

fn request(id: u64, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

fn call(name: &str, arguments: Value) -> Value {
    request(1, "tools/call", json!({ "name": name, "arguments": arguments }))
}

#[laravel::test]
async fn the_mcp_endpoint_needs_an_api_key(app: Application) -> laravel::Result<()> {
    app.post("/api/mcp")
        .json(request(1, "tools/list", json!({})))
        .await
        .assert_unauthorized();
    app.post("/api/mcp")
        .token("mu_wrong")
        .json(request(1, "tools/list", json!({})))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn legacy_clients_can_initialize(app: Application) -> laravel::Result<()> {
    create_key().await?;

    app.post("/api/mcp")
        .token(TOKEN)
        .json(request(
            1,
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1.0.0" },
            }),
        ))
        .await
        .assert_ok()
        .assert_json_path("jsonrpc", "2.0")
        .assert_json_path("id", 1)
        .assert_json_path("result.protocolVersion", "2025-06-18")
        .assert_json_path("result.serverInfo.name", "monitor-uptime")
        .assert_json_path("result.capabilities.tools", json!({}));

    app.post("/api/mcp")
        .token(TOKEN)
        .json(request(2, "initialize", json!({ "protocolVersion": "2024-11-05" })))
        .await
        .assert_json_path("result.protocolVersion", "2025-11-25");

    app.post("/api/mcp")
        .token(TOKEN)
        .json(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
        .await
        .assert_status(202);

    Ok(())
}

#[laravel::test]
async fn modern_clients_can_discover_the_server(app: Application) -> laravel::Result<()> {
    create_key().await?;

    let response = app
        .post("/api/mcp")
        .token(TOKEN)
        .json(request(
            7,
            "server/discover",
            json!({ "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-07-28" } }),
        ))
        .await;
    response
        .assert_ok()
        .assert_json_path("id", 7)
        .assert_json_path("result.resultType", "complete")
        .assert_json_path("result.supportedVersions", json!(["2026-07-28"]));
    assert_eq!(
        response.json()["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "monitor-uptime"
    );

    Ok(())
}

#[laravel::test]
async fn read_and_write_tools_are_listed(app: Application) -> laravel::Result<()> {
    create_key().await?;

    let response = app
        .post("/api/mcp")
        .token(TOKEN)
        .json(request(1, "tools/list", json!({})))
        .await;
    let body = response.json();
    let names: Vec<&str> = body["result"]["tools"]
        .as_array()
        .expect("a list of tools")
        .iter()
        .map(|tool| tool["name"].as_str().unwrap_or_default())
        .collect();

    assert_eq!(
        names,
        [
            "list_monitors",
            "get_monitor",
            "list_incidents",
            "list_alert_contacts",
            "list_monitor_groups",
            "create_monitor",
            "update_monitor",
            "pause_monitor",
            "resume_monitor",
        ]
    );
    assert_eq!(body["result"]["tools"][5]["annotations"]["readOnlyHint"], false);
    assert_eq!(body["result"]["tools"][1]["inputSchema"]["required"], json!(["id"]));
    assert_eq!(body["result"]["tools"][0]["annotations"]["readOnlyHint"], true);

    Ok(())
}

#[laravel::test]
async fn list_monitors_returns_each_monitor_with_its_status(app: Application) -> laravel::Result<()> {
    create_key().await?;
    let shop = create_down_shop().await?;

    let response = app
        .post("/api/mcp")
        .token(TOKEN)
        .json(call("list_monitors", json!({})))
        .await;
    let result = &response.json()["result"];

    assert_eq!(result["isError"], false);
    assert_eq!(result["structuredContent"]["monitors"][0]["id"], shop.id);
    assert_eq!(result["structuredContent"]["monitors"][0]["status"], "down");
    let text: Value =
        serde_json::from_str(result["content"][0]["text"].as_str().expect("a text block")).expect("JSON text");
    assert_eq!(text, result["structuredContent"]);

    Ok(())
}

#[laravel::test]
async fn get_monitor_gives_the_context_to_investigate(app: Application) -> laravel::Result<()> {
    create_key().await?;
    let shop = create_down_shop().await?;

    app.post("/api/mcp")
        .token(TOKEN)
        .json(call("get_monitor", json!({ "id": shop.id })))
        .await
        .assert_json_path("result.isError", false)
        .assert_json_path("result.structuredContent.repository", "AnthonyMarcelin/shop")
        .assert_json_path("result.structuredContent.agent_notes", "Logs in Sentry.")
        .assert_json_path(
            "result.structuredContent.open_incident.cause",
            "Status 502 is outside 200-299",
        )
        .assert_json_path("result.structuredContent.checks.0.status_code", 502);

    Ok(())
}

#[laravel::test]
async fn tool_mistakes_come_back_as_tool_errors(app: Application) -> laravel::Result<()> {
    create_key().await?;

    app.post("/api/mcp")
        .token(TOKEN)
        .json(call("get_monitor", json!({ "id": 999 })))
        .await
        .assert_ok()
        .assert_json_path("result.isError", true)
        .assert_json_path(
            "result.content.0.text",
            "No monitor with id 999. Call list_monitors to see the ids.",
        );

    let response = app
        .post("/api/mcp")
        .token(TOKEN)
        .json(call("get_monitor", json!({})))
        .await;
    assert_eq!(response.json()["result"]["isError"], true);

    Ok(())
}

#[laravel::test]
async fn list_incidents_can_keep_only_open_ones(app: Application) -> laravel::Result<()> {
    create_key().await?;
    let shop = create_down_shop().await?;
    create!(Incident {
        monitor_id: shop.id,
        started_at: Timestamp::now() - 48.hours(),
        resolved_at: Some(Timestamp::now() - 47.hours()),
        cause: "Timed out after 30 s",
    })
    .await?;

    let all = app
        .post("/api/mcp")
        .token(TOKEN)
        .json(call("list_incidents", json!({})))
        .await
        .json();
    let open = app
        .post("/api/mcp")
        .token(TOKEN)
        .json(call("list_incidents", json!({ "open": true })))
        .await
        .json();

    assert_eq!(
        all["result"]["structuredContent"]["incidents"].as_array().map(Vec::len),
        Some(2)
    );
    assert_eq!(
        open["result"]["structuredContent"]["incidents"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    assert!(open["result"]["structuredContent"]["incidents"][0]["resolved_at"].is_null());

    Ok(())
}

#[laravel::test]
async fn protocol_mistakes_come_back_as_json_rpc_errors(app: Application) -> laravel::Result<()> {
    create_key().await?;

    app.post("/api/mcp")
        .token(TOKEN)
        .json(request(3, "resources/list", json!({})))
        .await
        .assert_ok()
        .assert_json_path("id", 3)
        .assert_json_path("error.code", -32601);
    app.post("/api/mcp")
        .token(TOKEN)
        .json(call("delete_everything", json!({})))
        .await
        .assert_json_path("error.code", -32602);
    app.post("/api/mcp")
        .token(TOKEN)
        .header("content-type", "application/json")
        .body("{not json")
        .await
        .assert_status(400);
    app.post("/api/mcp")
        .token(TOKEN)
        .header("content-type", "text/plain")
        .body("{not json")
        .await
        .assert_status(400)
        .assert_json_path("error.code", -32700);
    app.post("/api/mcp")
        .token(TOKEN)
        .json(json!({ "jsonrpc": "2.0", "id": 4 }))
        .await
        .assert_status(400)
        .assert_json_path("error.code", -32600);

    Ok(())
}

#[laravel::test]
async fn the_endpoint_offers_no_event_stream(app: Application) -> laravel::Result<()> {
    create_key().await?;

    app.get("/api/mcp").token(TOKEN).await.assert_status(405);

    Ok(())
}

#[laravel::test]
async fn a_read_only_key_cannot_change_monitors(app: Application) -> laravel::Result<()> {
    create_key().await?;

    let response = app
        .post("/api/mcp")
        .token(TOKEN)
        .json(call(
            "create_monitor",
            json!({ "name": "Acme", "url": "https://acme.example.com" }),
        ))
        .await;
    let body = response.json();

    assert_eq!(body["result"]["isError"], true);
    assert!(
        body["result"]["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.contains("read-only"))
    );
    assert!(Monitor::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn create_monitor_fills_the_form_defaults(app: Application) -> laravel::Result<()> {
    create_key().await?;
    let anthony = contact("Anthony", true).await?;
    contact("Old address", false).await?;

    let response = app
        .post("/api/mcp")
        .token(WRITE_TOKEN)
        .json(call(
            "create_monitor",
            json!({ "name": "Acme shop", "url": "https://acme.example.com", "required_keyword": "" }),
        ))
        .await;
    let body = response.json();

    assert_eq!(body["result"]["isError"], false);
    assert_eq!(body["result"]["structuredContent"]["name"], "Acme shop");
    let monitors = Monitor::all().await?;
    assert_eq!(monitors.len(), 1);
    let monitor = &monitors[0];
    assert_eq!(monitor.url.as_deref(), Some("https://acme.example.com"));
    assert_eq!(monitor.interval_seconds, 300);
    assert_eq!(monitor.timeout_seconds, 30);
    assert_eq!((monitor.status_code_min, monitor.status_code_max), (200, 299));
    assert!(monitor.follow_redirects && monitor.check_ssl && monitor.check_domain);
    assert_eq!(monitor.down_confirmations, 2);
    assert_eq!(monitor.required_keyword, None);
    let contacts: Vec<u64> = monitor.alert_contacts().get().await?.iter().map(|c| c.id).collect();
    assert_eq!(contacts, [anthony.id]);

    Ok(())
}

#[laravel::test]
async fn an_invalid_monitor_is_refused_with_the_reasons(app: Application) -> laravel::Result<()> {
    create_key().await?;

    let response = app
        .post("/api/mcp")
        .token(WRITE_TOKEN)
        .json(call(
            "create_monitor",
            json!({ "name": "Acme", "url": "not a url", "interval_seconds": 5 }),
        ))
        .await;
    let body = response.json();
    let text = body["result"]["content"][0]["text"].as_str().unwrap_or_default();

    assert_eq!(body["result"]["isError"], true);
    assert!(text.starts_with("The monitor is not valid."), "{text}");
    assert!(text.contains("url") && text.contains("interval_seconds"), "{text}");
    assert!(Monitor::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn update_monitor_changes_only_the_fields_passed(app: Application) -> laravel::Result<()> {
    create_key().await?;
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://shop.example.com",
        required_keyword: "Add to cart",
        forbidden_keyword: "Fatal error",
    })
    .await?;

    let response = app
        .post("/api/mcp")
        .token(WRITE_TOKEN)
        .json(call(
            "update_monitor",
            json!({ "id": monitor.id, "interval_seconds": 60, "forbidden_keyword": null }),
        ))
        .await;

    assert_eq!(response.json()["result"]["isError"], false);
    let monitor = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(monitor.interval_seconds, 60);
    assert_eq!(monitor.name, "Shop");
    assert_eq!(monitor.url.as_deref(), Some("https://shop.example.com"));
    assert_eq!(monitor.required_keyword.as_deref(), Some("Add to cart"));
    assert_eq!(monitor.forbidden_keyword, None);

    Ok(())
}

#[laravel::test]
async fn monitors_can_be_paused_and_resumed(app: Application) -> laravel::Result<()> {
    create_key().await?;
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://shop.example.com",
    })
    .await?;

    let paused = app
        .post("/api/mcp")
        .token(WRITE_TOKEN)
        .json(call("pause_monitor", json!({ "id": monitor.id })))
        .await;
    assert_eq!(paused.json()["result"]["isError"], false);
    assert!(Monitor::find_or_fail(monitor.id).await?.paused);

    let resumed = app
        .post("/api/mcp")
        .token(WRITE_TOKEN)
        .json(call("resume_monitor", json!({ "id": monitor.id })))
        .await;
    assert_eq!(resumed.json()["result"]["isError"], false);
    assert!(!Monitor::find_or_fail(monitor.id).await?.paused);

    Ok(())
}

#[laravel::test]
async fn agents_can_list_alert_contacts(app: Application) -> laravel::Result<()> {
    create_key().await?;
    let anthony = contact("Anthony", true).await?;

    let response = app
        .post("/api/mcp")
        .token(TOKEN)
        .json(call("list_alert_contacts", json!({})))
        .await;
    let body = response.json();

    assert_eq!(
        body["result"]["structuredContent"]["alert_contacts"],
        json!([{ "id": anthony.id, "name": "Anthony", "kind": "email", "enabled": true }])
    );

    Ok(())
}

#[laravel::test]
async fn a_keyword_missing_from_the_page_is_refused(app: Application) -> laravel::Result<()> {
    let _http = laravel::http::client::fake().with("example.com", r#"<div id="root"></div>"#);
    create_key().await?;

    let response = app
        .post("/api/mcp")
        .token(WRITE_TOKEN)
        .json(call(
            "create_monitor",
            json!({ "name": "Acme", "url": "https://example.com", "required_keyword": "Book now" }),
        ))
        .await;
    let body = response.json();
    let text = body["result"]["content"][0]["text"].as_str().unwrap_or_default();

    assert_eq!(body["result"]["isError"], true);
    assert!(
        text.contains("required_keyword") && text.contains("view-source"),
        "{text}"
    );
    assert!(Monitor::all().await?.is_empty());

    Ok(())
}
