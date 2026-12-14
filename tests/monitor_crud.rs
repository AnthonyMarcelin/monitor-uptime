use app::models::{Monitor, User};
use laravel::http::client;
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

fn valid_form() -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "Example"),
        ("kind", "http"),
        ("url", "https://example.com"),
        ("interval_seconds", "60"),
        ("timeout_seconds", "10"),
        ("status_code_min", "200"),
        ("status_code_max", "399"),
        ("follow_redirects", "true"),
        ("down_confirmations", "3"),
    ]
}

fn form_with(field: &'static str, value: &'static str) -> Vec<(&'static str, &'static str)> {
    valid_form()
        .into_iter()
        .map(|(name, old)| (name, if name == field { value } else { old }))
        .collect()
}

#[laravel::test]
async fn guests_cannot_see_the_monitors(app: Application) {
    app.get("/monitors").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_monitors_are_listed_by_name(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    create!(Monitor {
        name: "Shop",
        url: "https://shop.example.com"
    })
    .await?;
    create!(Monitor {
        name: "Blog",
        url: "https://blog.example.com"
    })
    .await?;

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("monitors/Index")
        .has_count("monitors", 2)
        .equals("monitors.0.name", "Blog")
        .equals("monitors.1.name", "Shop");

    Ok(())
}

#[laravel::test]
async fn a_monitor_is_created_from_the_form(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/monitors")
        .acting_as(&user)
        .form(valid_form())
        .await
        .assert_redirect_to("/monitors");

    let monitors = Monitor::all().await?;
    assert_eq!(monitors.len(), 1);

    let monitor = &monitors[0];
    assert_eq!(monitor.name, "Example");
    assert_eq!(monitor.url.as_deref(), Some("https://example.com"));
    assert_eq!(monitor.interval_seconds, 60);
    assert_eq!(monitor.timeout_seconds, 10);
    assert_eq!(monitor.status_code_min, 200);
    assert_eq!(monitor.status_code_max, 399);
    assert!(monitor.follow_redirects);
    assert_eq!(monitor.down_confirmations, 3);

    Ok(())
}

#[laravel::test]
async fn an_unchecked_redirect_box_means_no_redirects(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let form: Vec<_> = valid_form()
        .into_iter()
        .filter(|(name, _)| *name != "follow_redirects")
        .collect();

    app.post("/monitors").acting_as(&user).form(form).await;

    let monitor = Monitor::query().first().await?.expect("a monitor was created");
    assert!(!monitor.follow_redirects);

    Ok(())
}

#[laravel::test]
async fn fields_outside_the_form_are_ignored(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let mut form = valid_form();
    form.push(("paused", "true"));

    app.post("/monitors").acting_as(&user).form(form).await;

    let monitor = Monitor::query().first().await?.expect("a monitor was created");
    assert!(!monitor.paused);

    Ok(())
}

#[laravel::test]
async fn invalid_values_are_rejected(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    let cases = [
        ("name", ""),
        ("url", "not a url"),
        ("url", "ftp://example.com"),
        ("interval_seconds", "10"),
        ("interval_seconds", "100000"),
        ("timeout_seconds", "0"),
        ("timeout_seconds", "61"),
        ("status_code_min", "99"),
        ("status_code_max", "600"),
        ("status_code_max", "199"),
        ("down_confirmations", ""),
        ("down_confirmations", "0"),
        ("down_confirmations", "6"),
    ];

    for (field, value) in cases {
        app.post("/monitors")
            .acting_as(&user)
            .from("/monitors")
            .form(form_with(field, value))
            .await
            .assert_redirect_back_with_errors(&[field]);
    }

    assert!(Monitor::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn the_timeout_cannot_exceed_the_interval(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let form: Vec<_> = form_with("interval_seconds", "30")
        .into_iter()
        .map(|(name, value)| {
            if name == "timeout_seconds" {
                (name, "45")
            } else {
                (name, value)
            }
        })
        .collect();

    app.post("/monitors")
        .acting_as(&user)
        .from("/monitors")
        .form(form)
        .await
        .assert_redirect_back_with_errors(&["timeout_seconds"]);

    Ok(())
}

#[laravel::test]
async fn error_messages_use_readable_labels(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let form: Vec<_> = valid_form()
        .into_iter()
        .map(|(name, value)| match name {
            "url" => (name, ""),
            "timeout_seconds" => (name, "61"),
            "status_code_min" => (name, "500"),
            "status_code_max" => (name, "200"),
            _ => (name, value),
        })
        .collect();

    app.post("/monitors")
        .acting_as(&user)
        .from("/monitors/create")
        .form(form)
        .await
        .assert_invalid_messages(&[
            ("url", "The URL field"),
            ("timeout_seconds", "The timeout field"),
            ("status_code_max", "The maximum status code field"),
            ("status_code_max", "500"),
        ]);

    Ok(())
}

async fn create_monitor() -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Old name",
        url: "https://old.example.com",
    })
    .await
}

#[laravel::test]
async fn a_monitor_is_updated_from_the_form(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor().await?;

    app.put(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .form(valid_form())
        .await
        .assert_redirect_to("/monitors");

    let updated = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(updated.name, "Example");
    assert_eq!(updated.url.as_deref(), Some("https://example.com"));
    assert_eq!(updated.interval_seconds, 60);
    assert_eq!(updated.timeout_seconds, 10);
    assert_eq!(updated.status_code_max, 399);

    Ok(())
}

#[laravel::test]
async fn an_invalid_update_leaves_the_monitor_unchanged(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor().await?;
    let edit_page = format!("/monitors/{}/edit", monitor.id);

    app.put(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .from(&edit_page)
        .form(form_with("url", "not a url"))
        .await
        .assert_redirect_back_with_errors(&["url"]);

    let stored = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(stored.name, "Old name");
    assert_eq!(stored.url.as_deref(), Some("https://old.example.com"));

    Ok(())
}

#[laravel::test]
async fn updating_a_missing_monitor_returns_404(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.put("/monitors/999")
        .acting_as(&user)
        .form(valid_form())
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_monitor_is_deleted(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor().await?;

    app.delete(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/monitors");

    assert!(Monitor::find(monitor.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn deleting_a_missing_monitor_returns_404(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.delete("/monitors/999").acting_as(&user).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_change_or_delete_a_monitor(app: Application) -> laravel::Result<()> {
    let monitor = create_monitor().await?;
    let url = format!("/monitors/{}", monitor.id);

    app.put(&url).form(valid_form()).await.assert_redirect_to("/login");
    app.delete(&url).await.assert_redirect_to("/login");

    let stored = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(stored.name, "Old name");

    Ok(())
}

#[laravel::test]
async fn the_create_form_is_shown(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.get("/monitors/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("monitors/Create");

    Ok(())
}

#[laravel::test]
async fn the_edit_form_holds_the_monitor(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor().await?;

    app.get(format!("/monitors/{}/edit", monitor.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("monitors/Edit")
        .equals("monitor.id", monitor.id)
        .equals("monitor.name", "Old name")
        .equals("monitor.url", "https://old.example.com");

    Ok(())
}

#[laravel::test]
async fn editing_a_missing_monitor_returns_404(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.get("/monitors/999/edit").acting_as(&user).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_see_the_forms(app: Application) -> laravel::Result<()> {
    let monitor = create_monitor().await?;

    app.get("/monitors/create").await.assert_redirect_to("/login");
    app.get(format!("/monitors/{}/edit", monitor.id))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

fn form_with_guards<'a>(required: &'a str, forbidden: &'a str, min_bytes: &'a str) -> Vec<(&'a str, &'a str)> {
    let mut form = valid_form();
    form.push(("required_keyword", required));
    form.push(("forbidden_keyword", forbidden));
    form.push(("min_body_bytes", min_bytes));
    form
}

#[laravel::test]
async fn content_guards_are_saved_from_the_form(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", "<button>Add to cart</button>");
    let user = create_account().await?;

    app.post("/monitors")
        .acting_as(&user)
        .form(form_with_guards("Add to cart", "Fatal error", "500"))
        .await
        .assert_redirect_to("/monitors");

    let monitor = Monitor::query().first().await?.expect("a monitor was created");
    assert_eq!(monitor.required_keyword.as_deref(), Some("Add to cart"));
    assert_eq!(monitor.forbidden_keyword.as_deref(), Some("Fatal error"));
    assert_eq!(monitor.min_body_bytes, Some(500));

    Ok(())
}

#[laravel::test]
async fn empty_content_guards_are_saved_as_null(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/monitors")
        .acting_as(&user)
        .form(form_with_guards("", "  ", ""))
        .await
        .assert_redirect_to("/monitors");

    let monitor = Monitor::query().first().await?.expect("a monitor was created");
    assert_eq!(monitor.required_keyword, None);
    assert_eq!(monitor.forbidden_keyword, None);
    assert_eq!(monitor.min_body_bytes, None);

    Ok(())
}

#[laravel::test]
async fn invalid_content_guards_are_rejected(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let too_long = "x".repeat(256);

    let cases = [
        ("required_keyword", form_with_guards(&too_long, "", "")),
        ("forbidden_keyword", form_with_guards("", &too_long, "")),
        ("min_body_bytes", form_with_guards("", "", "0")),
        ("min_body_bytes", form_with_guards("", "", "10485761")),
    ];

    for (field, form) in cases {
        app.post("/monitors")
            .acting_as(&user)
            .from("/monitors/create")
            .form(form)
            .await
            .assert_redirect_back_with_errors(&[field]);
    }

    assert!(Monitor::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_content_guard_is_cleared_on_edit(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://example.com",
        required_keyword: Some("Add to cart"),
        min_body_bytes: Some(500),
    })
    .await?;

    app.put(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .form(form_with_guards("", "", ""))
        .await
        .assert_redirect_to("/monitors");

    let updated = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(updated.required_keyword, None);
    assert_eq!(updated.min_body_bytes, None);

    Ok(())
}

#[laravel::test]
async fn down_confirmations_are_saved_from_the_form(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor().await?;
    assert_eq!(monitor.down_confirmations, 2);

    app.put(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .form(form_with("down_confirmations", "5"))
        .await
        .assert_redirect_to("/monitors");

    assert_eq!(Monitor::find_or_fail(monitor.id).await?.down_confirmations, 5);

    Ok(())
}

#[laravel::test]
async fn a_required_keyword_missing_from_the_page_is_refused(app: Application) -> laravel::Result<()> {
    // The page as the server sends it: the visible text is added later by JavaScript.
    let _http = client::fake().with("example.com", r#"<div id="root"></div>"#);
    let user = create_account().await?;

    app.post("/monitors")
        .acting_as(&user)
        .from("/monitors/create")
        .form(form_with_guards("Pratiques", "", ""))
        .await
        .assert_redirect_back_with_errors(&["required_keyword"]);

    assert!(Monitor::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_forbidden_keyword_already_on_the_page_is_refused(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", "<p>Fatal error</p>");
    let user = create_account().await?;

    app.post("/monitors")
        .acting_as(&user)
        .from("/monitors/create")
        .form(form_with_guards("", "fatal ERROR", ""))
        .await
        .assert_redirect_back_with_errors(&["forbidden_keyword"]);

    assert!(Monitor::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn keywords_are_kept_when_the_page_cannot_be_loaded(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", client::failed_connection());
    let user = create_account().await?;

    app.post("/monitors")
        .acting_as(&user)
        .form(form_with_guards("Add to cart", "", ""))
        .await
        .assert_redirect_to("/monitors");

    let monitor = Monitor::query().first().await?.expect("a monitor was created");
    assert_eq!(monitor.required_keyword.as_deref(), Some("Add to cart"));

    Ok(())
}

#[laravel::test]
async fn keywords_are_not_checked_on_an_error_page(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", client::response().status(503).body("Maintenance"));
    let user = create_account().await?;

    app.post("/monitors")
        .acting_as(&user)
        .form(form_with_guards("Add to cart", "", ""))
        .await
        .assert_redirect_to("/monitors");

    assert_eq!(Monitor::all().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn unchanged_keywords_are_not_checked_again_on_edit(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("example.com", "<p>Something else</p>");
    let user = create_account().await?;
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://example.com",
        required_keyword: Some("Add to cart"),
    })
    .await?;

    app.put(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .form(form_with_guards("Add to cart", "", ""))
        .await
        .assert_redirect_to("/monitors");

    http.assert_sent_count(0);

    Ok(())
}
