use laravel::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::http::handlers::api;
use crate::models::Monitor;

const MODERN_VERSIONS: [&str; 1] = ["2026-07-28"];
const LEGACY_VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
const LIST_TTL_MS: u64 = 3_600_000;

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

const INSTRUCTIONS: &str = "Read-only access to monitor-uptime, which checks websites and services. \
Start with list_incidents (open: true) to see what is down right now, then call get_monitor for the \
repository, the notes left for agents, the open incident and the latest checks of a monitor.";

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
        "tools/call" => call_tool(rpc.params).await,
        method => Err(RpcError::new(METHOD_NOT_FOUND, format!("Unknown method {method}."))),
    };

    Ok(match outcome {
        Ok(result) => Json(json!({ "jsonrpc": "2.0", "id": id, "result": complete(result) })).into_response(),
        Err(error) => error_response(id, error),
    })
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
        ],
        "ttlMs": LIST_TTL_MS,
        "cacheScope": "public",
    })
}

async fn call_tool(params: Value) -> Result<Value, RpcError> {
    let call: ToolCall =
        serde_json::from_value(params).map_err(|_| RpcError::new(INVALID_PARAMS, "tools/call needs a tool name."))?;

    let outcome = match call.name.as_str() {
        "list_monitors" => list_monitors().await,
        "get_monitor" => get_monitor(call.arguments).await,
        "list_incidents" => list_incidents(call.arguments).await,
        name => return Err(RpcError::new(INVALID_PARAMS, format!("Unknown tool {name}."))),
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

async fn get_monitor(raw: Value) -> Result<Value, String> {
    let MonitorArguments { id } = arguments(raw)?;
    let monitor = Monitor::find(id)
        .await
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("No monitor with id {id}. Call list_monitors to see the ids."))?;
    let detail = api::monitor_detail(&monitor).await.map_err(|error| error.to_string())?;

    serde_json::to_value(detail).map_err(|error| error.to_string())
}

async fn list_incidents(raw: Value) -> Result<Value, String> {
    let IncidentArguments { open } = arguments(raw)?;
    let incidents = api::incident_list(open).await.map_err(|error| error.to_string())?;

    Ok(json!({ "incidents": incidents }))
}
