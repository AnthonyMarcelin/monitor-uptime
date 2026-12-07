use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;
use laravel::routing::{Action, resource};
use laravel::session::StartSession;

use crate::http::handlers::{
    alert_contacts, api_keys, auth, heartbeats, maintenance_windows, monitor_groups, monitors, status_pages,
};

pub fn routes(route: &mut Router) {
    route.redirect("/", "/monitors");

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
    });

    route.get("/status/{status_page:slug}", status_pages::public);

    route
        .any("/heartbeat/{monitor:heartbeat_token}", heartbeats::ping)
        .without_middleware::<PreventRequestForgery>()
        .without_middleware::<StartSession>();

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);
        route.post("/monitors/bulk", monitors::bulk);
        resource!(monitors);
        resource!(alert_contacts).except([Action::Show]);
        route.post("/alert-contacts/{alert_contact}/test", alert_contacts::send_test);
        resource!(status_pages).except([Action::Show]);
        resource!(maintenance_windows).except([Action::Show]);
        resource!(monitor_groups::{index, store, update, destroy});
        resource!(api_keys::{index, store, destroy});
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>()
        .without_middleware::<StartSession>();
}
