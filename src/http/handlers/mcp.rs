use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Validate, ValidationError};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::http::handlers::api;
use crate::http::handlers::monitors::{self, MonitorForm};
use crate::models::{AlertContact, ApiKey, Monitor, MonitorGroup};
use crate::services::Checker;

const MODERN_VERSIONS: [&str; 1] = ["2026-07-28"];
const LEGACY_VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
const LIST_TTL_MS: u64 = 3_600_000;

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

const INSTRUCTIONS: &str = "Access to monitor-uptime, which checks websites and services. \
Start with list_incidents (open: true) to see what is down right now, then call get_monitor for the \
repository, the notes left for agents, the open incident and the latest checks of a monitor. \
With a key that allows changes, create_monitor adds a monitor with sensible defaults (HTTP, every 5 minutes, \
2xx accepted, every enabled alert contact), update_monitor changes only the fields you pass, and \
pause_monitor or resume_monitor stop and restart checks. Monitors cannot be deleted through MCP.";

const READ_ONLY_KEY: &str = "This API key is read-only. Create a key with \"Allow changes\" in monitor-uptime, \
under API keys, to create or change monitors.";

#[derive(Deserialize)]
struct RpcRequest {
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Deserialize)]
struct ToolCall {
    name: String,
    #[serde(default)]
    arguments: Value,
}

#[derive(Deserialize)]
struct MonitorArguments {
    id: u64,
}

#[derive(Deserialize)]
struct IncidentArguments {
    #[serde(default)]
    open: bool,
}

struct RpcError {
    code: i64,
    message: String,
}

impl RpcError {
    fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

pub async fn handle(request: Request) -> laravel::Result<Response> {
    let can_write = key_can_write(&request).await?;
    let body: &[u8] = request.content().map(AsRef::as_ref).unwrap_or_default();
    let Ok(message) = serde_json::from_slice::<Value>(body) else {
        return Ok(error_response(
            Value::Null,
            RpcError::new(PARSE_ERROR, "The body is not valid JSON."),
        ));
    };
    let Ok(rpc) = serde_json::from_value::<RpcRequest>(message) else {
        return Ok(error_response(
            Value::Null,
            RpcError::new(INVALID_REQUEST, "Expected a single JSON-RPC request with a method."),
        ));
    };
    let Some(id) = rpc.id else {
        return Ok(StatusCode::ACCEPTED.into_response());
    };

    let outcome = match rpc.method.as_str() {
        "initialize" => Ok(initialize(&rpc.params)),
        "server/discover" => Ok(discover()),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(tools_list()),
        "tools/call" => call_tool(rpc.params, can_write).await,
        method => Err(RpcError::new(METHOD_NOT_FOUND, format!("Unknown method {method}."))),
    };

    Ok(match outcome {
        Ok(result) => Json(json!({ "jsonrpc": "2.0", "id": id, "result": complete(result) })).into_response(),
        Err(error) => error_response(id, error),
    })
}

async fn key_can_write(request: &Request) -> laravel::Result<bool> {
    let Some(token) = request.bearer_token() else {
        return Ok(false);
    };
    let key = ApiKey::first_where(ApiKey::token_hash.eq(ApiKey::hash(token))).await?;

    Ok(key.is_some_and(|key| key.can_write))
}

pub async fn reject_streams() -> StatusCode {
    StatusCode::METHOD_NOT_ALLOWED
}

fn error_response(id: Value, error: RpcError) -> Response {
    let status = match error.code {
        PARSE_ERROR | INVALID_REQUEST => StatusCode::BAD_REQUEST,
        _ => StatusCode::OK,
    };

    (
        status,
        Json(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": error.code, "message": error.message },
        })),
    )
        .into_response()
}

fn server_info() -> Value {
    json!({ "name": "monitor-uptime", "version": env!("CARGO_PKG_VERSION") })
}

fn complete(mut result: Value) -> Value {
    if let Some(object) = result.as_object_mut() {
        object.insert("resultType".into(), json!("complete"));
        object.insert(
            "_meta".into(),
            json!({ "io.modelcontextprotocol/serverInfo": server_info() }),
        );
    }

    result
}

fn initialize(params: &Value) -> Value {
    let requested = params["protocolVersion"].as_str().unwrap_or_default();
    let version = LEGACY_VERSIONS
        .into_iter()
        .find(|version| *version == requested)
        .unwrap_or(LEGACY_VERSIONS[0]);

    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": server_info(),
        "instructions": INSTRUCTIONS,
    })
}

fn discover() -> Value {
    json!({
        "supportedVersions": MODERN_VERSIONS,
        "capabilities": { "tools": {} },
        "instructions": INSTRUCTIONS,
        "ttlMs": LIST_TTL_MS,
        "cacheScope": "public",
    })
}

fn tools_list() -> Value {
    let read_only = json!({ "readOnlyHint": true, "openWorldHint": false });

    json!({
        "tools": [
            {
                "name": "list_monitors",
                "title": "List monitors",
                "description": "Every monitor with its type, target, status (up, down or null before the first check), \
                    pause state, last check time and uptime over 24 hours, 7 days and 30 days.",
                "inputSchema": { "type": "object", "properties": {} },
                "annotations": read_only,
            },
            {
                "name": "get_monitor",
                "title": "Get a monitor",
                "description": "One monitor in detail: the repository behind it, the notes left for agents, \
                    the open incident if it is down, its last 10 incidents and its last 20 checks \
                    (status code, latency, error).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "integer", "description": "The monitor id, from list_monitors or an alert." },
                    },
                    "required": ["id"],
                },
                "annotations": read_only,
            },
            {
                "name": "list_incidents",
                "title": "List incidents",
                "description": "The latest 50 incidents (down periods) across all monitors, newest first, with their cause \
                    and duration. Set open to true to get only the monitors that are down right now.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "open": { "type": "boolean", "description": "Only incidents that are not resolved yet." },
                    },
                },
                "annotations": read_only,
            },
            {
                "name": "list_alert_contacts",
                "title": "List alert contacts",
                "description": "Every alert contact (email, ntfy, Slack, Discord, Telegram, webhook) with its id, \
                    name and whether it is enabled. Pass their ids as alert_contact_ids to create_monitor or update_monitor.",
                "inputSchema": { "type": "object", "properties": {} },
                "annotations": read_only,
            },
            {
                "name": "list_monitor_groups",
                "title": "List monitor groups",
                "description": "Every monitor group, such as one per client, with its id. Pass an id as group_id.",
                "inputSchema": { "type": "object", "properties": {} },
                "annotations": read_only,
            },
            {
                "name": "create_monitor",
                "title": "Create a monitor",
                "description": "Adds a monitor and returns it in detail. Only name and the target are needed: url for http, \
                    host for ping, port and dns, host and port for port. Unset fields take the defaults of the web form: \
                    checks every 300 seconds with a 30 second timeout, status 200-299, redirects followed, SSL and domain \
                    expiry watched, 2 failed checks before down, every enabled alert contact. Needs a key that allows changes.",
                "inputSchema": { "type": "object", "properties": monitor_fields(), "required": ["name"] },
                "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false },
            },
            {
                "name": "update_monitor",
                "title": "Update a monitor",
                "description": "Changes the fields you pass on a monitor and keeps the others. Pass null to clear an optional \
                    field such as a keyword. alert_contact_ids replaces the whole list. Needs a key that allows changes.",
                "inputSchema": {
                    "type": "object",
                    "properties": with_id(monitor_fields()),
                    "required": ["id"],
                },
                "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false },
            },
            {
                "name": "pause_monitor",
                "title": "Pause a monitor",
                "description": "Stops checking a monitor and sends no alert for it until it is resumed. Needs a key that allows changes.",
                "inputSchema": { "type": "object", "properties": with_id(Map::new()), "required": ["id"] },
                "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false },
            },
            {
                "name": "resume_monitor",
                "title": "Resume a monitor",
                "description": "Restarts the checks of a paused monitor. Needs a key that allows changes.",
                "inputSchema": { "type": "object", "properties": with_id(Map::new()), "required": ["id"] },
                "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false },
            },
        ],
        "ttlMs": LIST_TTL_MS,
        "cacheScope": "public",
    })
}

async fn call_tool(params: Value, can_write: bool) -> Result<Value, RpcError> {
    let call: ToolCall =
        serde_json::from_value(params).map_err(|_| RpcError::new(INVALID_PARAMS, "tools/call needs a tool name."))?;

    let writes = matches!(
        call.name.as_str(),
        "create_monitor" | "update_monitor" | "pause_monitor" | "resume_monitor"
    );
    let outcome = if writes && !can_write {
        Err(READ_ONLY_KEY.to_string())
    } else {
        match call.name.as_str() {
            "list_monitors" => list_monitors().await,
            "get_monitor" => get_monitor(call.arguments).await,
            "list_incidents" => list_incidents(call.arguments).await,
            "list_alert_contacts" => list_alert_contacts().await,
            "list_monitor_groups" => list_monitor_groups().await,
            "create_monitor" => create_monitor(call.arguments).await,
            "update_monitor" => update_monitor(call.arguments).await,
            "pause_monitor" => pause_monitor(call.arguments).await,
            "resume_monitor" => resume_monitor(call.arguments).await,
            name => return Err(RpcError::new(INVALID_PARAMS, format!("Unknown tool {name}."))),
        }
    };

    Ok(match outcome {
        Ok(data) => json!({
            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&data).unwrap_or_default() }],
            "structuredContent": data,
            "isError": false,
        }),
        Err(message) => json!({
            "content": [{ "type": "text", "text": message }],
            "isError": true,
        }),
    })
}

fn arguments<T: for<'de> Deserialize<'de>>(arguments: Value) -> Result<T, String> {
    let arguments = if arguments.is_null() { json!({}) } else { arguments };

    serde_json::from_value(arguments).map_err(|error| format!("Invalid arguments: {error}."))
}

async fn list_monitors() -> Result<Value, String> {
    let monitors = api::monitor_list().await.map_err(|error| error.to_string())?;

    Ok(json!({ "monitors": monitors }))
}

async fn find_monitor(raw: &Value) -> Result<Monitor, String> {
    let MonitorArguments { id } = arguments(raw.clone())?;

    Monitor::find(id)
        .await
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("No monitor with id {id}. Call list_monitors to see the ids."))
}

async fn detail(monitor: &Monitor) -> Result<Value, String> {
    let detail = api::monitor_detail(monitor).await.map_err(|error| error.to_string())?;

    serde_json::to_value(detail).map_err(|error| error.to_string())
}

async fn get_monitor(raw: Value) -> Result<Value, String> {
    detail(&find_monitor(&raw).await?).await
}

async fn list_incidents(raw: Value) -> Result<Value, String> {
    let IncidentArguments { open } = arguments(raw)?;
    let incidents = api::incident_list(open).await.map_err(|error| error.to_string())?;

    Ok(json!({ "incidents": incidents }))
}

async fn list_alert_contacts() -> Result<Value, String> {
    let contacts = AlertContact::query()
        .order_by(AlertContact::name)
        .get()
        .await
        .map_err(|error| error.to_string())?;
    let contacts: Vec<Value> = contacts
        .into_iter()
        .map(|contact| json!({ "id": contact.id, "name": contact.name, "kind": contact.kind, "enabled": contact.enabled }))
        .collect();

    Ok(json!({ "alert_contacts": contacts }))
}

async fn list_monitor_groups() -> Result<Value, String> {
    let groups = MonitorGroup::query()
        .order_by(MonitorGroup::name)
        .get()
        .await
        .map_err(|error| error.to_string())?;
    let groups: Vec<Value> = groups
        .into_iter()
        .map(|group| json!({ "id": group.id, "name": group.name }))
        .collect();

    Ok(json!({ "monitor_groups": groups }))
}

async fn create_monitor(raw: Value) -> Result<Value, String> {
    let enabled_contacts: Vec<u64> = AlertContact::query()
        .filter(AlertContact::enabled.eq(true))
        .get()
        .await
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|contact| contact.id)
        .collect();
    let defaults = json!({
        "kind": "http",
        "interval_seconds": 300,
        "timeout_seconds": 30,
        "status_code_min": 200,
        "status_code_max": 299,
        "follow_redirects": true,
        "check_ssl": true,
        "check_domain": true,
        "down_confirmations": 2,
        "grace_seconds": 300,
        "alert_contact_ids": enabled_contacts,
    });
    let form = validated_form(defaults, raw).await?;
    keywords_on_page(&form, None).await?;
    let monitor = monitors::create_monitor(&form)
        .await
        .map_err(|error| error.to_string())?;

    detail(&monitor).await
}

async fn update_monitor(raw: Value) -> Result<Value, String> {
    let mut monitor = find_monitor(&raw).await?;
    let contact_ids: Vec<u64> = monitor
        .alert_contacts()
        .get()
        .await
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|contact| contact.id)
        .collect();
    let mut current = serde_json::to_value(&monitor).map_err(|error| error.to_string())?;
    current["alert_contact_ids"] = json!(contact_ids);
    let mut changes = raw;
    if let Some(changes) = changes.as_object_mut() {
        changes.remove("id");
    }
    let form = validated_form(current, changes).await?;
    keywords_on_page(&form, Some(&monitor)).await?;
    monitors::update_monitor(&mut monitor, &form)
        .await
        .map_err(|error| error.to_string())?;

    detail(&monitor).await
}

async fn pause_monitor(raw: Value) -> Result<Value, String> {
    let mut monitor = find_monitor(&raw).await?;
    update!(monitor { paused: true })
        .await
        .map_err(|error| error.to_string())?;

    detail(&monitor).await
}

async fn resume_monitor(raw: Value) -> Result<Value, String> {
    let monitor = find_monitor(&raw).await?;
    monitors::resume(&[monitor.id], Timestamp::now())
        .await
        .map_err(|error| error.to_string())?;

    detail(&find_monitor(&raw).await?).await
}

async fn keywords_on_page(form: &MonitorForm, current: Option<&Monitor>) -> Result<(), String> {
    let problems = monitors::keyword_problems(form, current, &Checker::default()).await;
    if problems.is_empty() {
        return Ok(());
    }
    let messages: Vec<String> = problems
        .into_iter()
        .map(|(field, message)| format!("{field}: {message}"))
        .collect();

    Err(format!("The monitor is not valid. {}", messages.join(" ")))
}

async fn validated_form(base: Value, changes: Value) -> Result<MonitorForm, String> {
    let mut fields = match base {
        Value::Object(fields) => fields,
        _ => Map::new(),
    };
    match changes {
        Value::Object(changes) => fields.extend(changes),
        Value::Null => {}
        _ => return Err("Invalid arguments: expected an object.".to_string()),
    }
    for value in fields.values_mut() {
        if value.as_str().is_some_and(|text| text.trim().is_empty()) {
            *value = Value::Null;
        }
    }

    let form: MonitorForm =
        serde_json::from_value(Value::Object(fields)).map_err(|error| format!("Invalid arguments: {error}."))?;

    match form.validate().await {
        Ok(()) => Ok(form),
        Err(ValidationError::Invalid(errors)) => {
            let messages: Vec<String> = errors
                .errors()
                .into_iter()
                .flat_map(|(field, messages)| messages.iter().map(move |message| format!("{field}: {message}")))
                .collect();

            Err(format!("The monitor is not valid. {}", messages.join(" ")))
        }
        Err(ValidationError::Failed(error)) => Err(error.to_string()),
    }
}

fn with_id(mut fields: Map<String, Value>) -> Map<String, Value> {
    fields.insert(
        "id".into(),
        json!({ "type": "integer", "description": "The monitor id, from list_monitors." }),
    );

    fields
}

fn monitor_fields() -> Map<String, Value> {
    let fields = json!({
        "name": { "type": "string", "description": "A short name shown in the list, like \"Acme shop\"." },
        "kind": { "type": "string", "enum": ["http", "heartbeat", "port", "ping", "dns"], "description": "What to check. Defaults to http." },
        "url": { "type": "string", "description": "For http: the full URL, starting with https:// or http://." },
        "host": { "type": "string", "description": "For port, ping and dns: a host name or IP address, without scheme or path." },
        "port": { "type": "integer", "description": "For port: the TCP port, 1 to 65535." },
        "dns_record_type": { "type": "string", "enum": ["a", "aaaa", "cname", "mx", "ns", "txt"], "description": "For dns: the record to resolve." },
        "dns_expected": { "type": ["string", "null"], "description": "For dns: expected values, one per line. Empty accepts any answer." },
        "group_id": { "type": ["integer", "null"], "description": "The group, from list_monitor_groups." },
        "interval_seconds": { "type": "integer", "description": "Seconds between checks, 30 to 86400. Default 300." },
        "timeout_seconds": { "type": "integer", "description": "Seconds before a check fails, 1 to 60 and at most the interval. Default 30." },
        "status_code_min": { "type": "integer", "description": "Lowest accepted HTTP status. Default 200." },
        "status_code_max": { "type": "integer", "description": "Highest accepted HTTP status. Default 299." },
        "follow_redirects": { "type": "boolean", "description": "Follow HTTP redirects. Default true." },
        "grace_seconds": { "type": "integer", "description": "For heartbeat: extra seconds allowed after the interval. Default 300." },
        "down_confirmations": { "type": "integer", "description": "Failed checks in a row before down, 1 to 5. Default 2." },
        "required_keyword": { "type": ["string", "null"], "description": "Down if this text is missing from the page. Case does not matter." },
        "forbidden_keyword": { "type": ["string", "null"], "description": "Down if this text appears on the page. Case does not matter." },
        "min_body_bytes": { "type": ["integer", "null"], "description": "Down if the page is smaller than this many bytes." },
        "check_ssl": { "type": "boolean", "description": "Watch the SSL certificate expiry. Default true." },
        "check_domain": { "type": "boolean", "description": "Watch the domain name expiry. Default true." },
        "repository": { "type": ["string", "null"], "description": "The code behind it, like owner/repo, for agents investigating a down." },
        "agent_notes": { "type": ["string", "null"], "description": "Notes for an agent investigating a down: logs, deploy, owner." },
        "alert_contact_ids": { "type": "array", "items": { "type": "integer" }, "description": "Contacts to alert, from list_alert_contacts. Defaults to every enabled contact on create." },
    });

    match fields {
        Value::Object(fields) => fields,
        _ => Map::new(),
    }
}
