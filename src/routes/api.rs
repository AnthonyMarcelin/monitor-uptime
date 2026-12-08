use laravel::auth::Authenticate;
use laravel::prelude::*;
use serde_json::json;

use crate::http::guards::ApiTokens;
use crate::http::handlers::{api, mcp};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.middleware(Authenticate::via::<ApiTokens>()).group(|route| {
        route.get("/monitors", api::monitors);
        route.get("/monitors/{monitor}", api::monitor);
        route.get("/incidents", api::incidents);
        route.post("/mcp", mcp::handle);
        route.get("/mcp", mcp::reject_streams);
    });

    route.fallback(async || laravel::abort(404));
}
