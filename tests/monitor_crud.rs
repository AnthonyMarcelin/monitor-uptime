use app::models::{Monitor, User};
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

// A valid form, as the browser would send it. Tests override one field to break it.
fn valid_form() -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "Example"),
        ("url", "https://example.com"),
        ("interval_seconds", "60"),
        ("timeout_seconds", "10"),
        ("status_code_min", "200"),
        ("status_code_max", "399"),
        ("follow_redirects", "true"),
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

    // The page component isn't checked yet: monitors/Index.vue comes with the frontend step.
    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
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
    assert_eq!(monitor.url, "https://example.com");
    assert_eq!(monitor.interval_seconds, 60);
    assert_eq!(monitor.timeout_seconds, 10);
    assert_eq!(monitor.status_code_min, 200);
    assert_eq!(monitor.status_code_max, 399);
    assert!(monitor.follow_redirects);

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

    // Each case breaks one rule of MonitorForm.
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
