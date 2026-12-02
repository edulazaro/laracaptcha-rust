mod common;

use laravel::testing::prelude::*;

use common::{app, v3};

#[laravel::test(app = app)]
async fn the_turnstile_widget_renders(app: Application) {
    let page = app.get("/register").await;

    page.assert_ok();
    page.assert_see(r#"<div class="cf-turnstile" data-laracaptcha="turnstile""#);
    page.assert_see(r#"data-sitekey="turnstile-site-key""#);
    page.assert_see(r#"data-script="https://challenges.cloudflare.com/turnstile/v0/api.js""#);
    page.assert_see(r#"data-theme="auto""#);
    page.assert_dont_see("data-laracaptcha-defer=");
}

#[laravel::test(app = app)]
async fn the_widget_is_drawn_by_the_packages_own_script(app: Application) {
    let page = app.get("/register").await;

    page.assert_see("<script data-navigate-once data-laracaptcha-loader>");
    page.assert_see("render=explicit");
    page.assert_see("document.addEventListener('livewire:navigated', scan)");
    page.assert_see("hold(el, widget)");
    page.assert_see("resume(widget)");
    page.assert_see("'error-callback'");
    page.assert_see(":not([data-laracaptcha-defer])");
    page.assert_see("draw: drawDeferred");
}

#[laravel::test(app = app)]
async fn the_loader_is_rendered_once_however_many_widgets(app: Application) {
    let body = app.get("/widgets").await.text();

    assert_eq!(body.matches("data-laracaptcha=\"").count(), 2);
    assert_eq!(
        body.matches("<script data-navigate-once data-laracaptcha-loader>")
            .count(),
        1
    );
}

#[laravel::test(app = app)]
async fn recaptcha_v2_has_no_auto_theme(app: Application) {
    let page = app.get("/widgets").await;

    page.assert_see(r#"<div class="g-recaptcha" data-laracaptcha="recaptcha_v2""#);
    page.assert_see(r#"data-sitekey="v2-site-key""#);
    page.assert_see(r#"data-script="https://www.google.com/recaptcha/api.js""#);
    page.assert_see(r#"data-theme="light""#);
}

#[laravel::test(app = app)]
async fn turnstile_takes_an_action_a_language_and_a_theme_and_merges_the_class(app: Application) {
    let page = app.get("/widgets").await;

    page.assert_see(r#"class="cf-turnstile mb-4""#);
    page.assert_see(r#"data-theme="dark""#);
    page.assert_see(r#"data-action="login""#);
    page.assert_see(r#"data-language="es""#);
    page.assert_dont_see(r#" action="login""#);
    page.assert_dont_see(r#" language="es""#);
}

#[laravel::test(app = app)]
async fn the_recaptcha_v3_widget_is_a_hidden_input_tagged_with_its_action(app: Application) {
    let page = app.get("/v3").await;

    page.assert_see(r#"<input type="hidden" name="g-recaptcha-response" value="""#);
    page.assert_see(r#"data-laracaptcha="recaptcha_v3""#);
    page.assert_see(r#"data-action="register""#);
    page.assert_see(r#"data-script="https://www.google.com/recaptcha/api.js?render=v3-site-key""#);
    page.assert_see("data-laracaptcha-v3");
    page.assert_see("lib.execute(key");
}

#[laravel::test(app = app)]
async fn the_widget_is_escaped(_app: Application) {
    let widget = laracaptcha::Widget {
        attributes: vec![("data-x".to_owned(), "\"><script>".to_owned())],
        ..Default::default()
    };
    let manager = laracaptcha::manager().await.unwrap();

    let html = widget.render(&manager).unwrap();

    assert!(html.contains(r#"data-x="&quot;&gt;&lt;script&gt;""#));
    assert!(!html.contains("<script>"));
}

#[laravel::test(app = app)]
async fn defer_marks_the_widget_for_the_page_to_ask_for(_app: Application) {
    let manager = laracaptcha::manager().await.unwrap();

    for driver in ["turnstile", "recaptcha_v2", "recaptcha_v3"] {
        let deferred = laracaptcha::Widget {
            driver: Some(driver.to_owned()),
            defer: true,
            ..Default::default()
        };
        let plain = laracaptcha::Widget {
            driver: Some(driver.to_owned()),
            ..Default::default()
        };

        assert!(deferred.render(&manager).unwrap().contains(" data-laracaptcha-defer"));
        assert!(!plain.render(&manager).unwrap().contains("data-laracaptcha-defer"));
    }
}

#[laravel::test(app = v3)]
async fn recaptcha_v3_defaults_to_the_submit_action(app: Application) {
    let manager = laracaptcha::manager().await.unwrap();
    let html = laracaptcha::Widget::default().render(&manager).unwrap();

    assert!(html.contains(r#"data-action="submit""#));

    let _ = app;
}

#[laravel::test(app = app)]
async fn the_fake_renders_nothing(app: Application) {
    laracaptcha::fake(true, None).await.unwrap();

    let body = app.get("/register").await.text();

    assert!(!body.contains("data-laracaptcha"));
    assert!(!body.contains("<script"));
}
