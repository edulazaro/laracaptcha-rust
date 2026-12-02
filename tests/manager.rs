mod common;

use std::sync::Arc;

use async_trait::async_trait;
use laracaptcha::{CaptchaDriver, LaracaptchaServiceProvider, VerificationResult};
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;

use common::{app, v3};

#[laravel::test(app = app)]
async fn the_default_driver_comes_from_the_configuration(_app: Application) {
    assert_eq!(laracaptcha::driver(None).await.unwrap().name(), "turnstile");
    assert_eq!(laracaptcha::manager().await.unwrap().default_driver(), "turnstile");
}

#[laravel::test(app = v3)]
async fn the_default_driver_can_be_another_one(_app: Application) {
    assert_eq!(laracaptcha::driver(None).await.unwrap().name(), "recaptcha_v3");
}

#[laravel::test(app = app)]
async fn a_driver_can_be_asked_for_by_name(_app: Application) {
    assert_eq!(
        laracaptcha::driver(Some("recaptcha_v2")).await.unwrap().name(),
        "recaptcha_v2"
    );
    assert_eq!(
        laracaptcha::driver(Some("recaptcha_v3")).await.unwrap().name(),
        "recaptcha_v3"
    );
}

#[laravel::test(app = app)]
async fn an_unknown_driver_is_an_error(_app: Application) {
    let error = laracaptcha::driver(Some("hcaptcha")).await.err().expect("an error");

    assert!(error.to_string().contains("Driver [hcaptcha] not supported."));
}

#[laravel::test(app = app)]
async fn a_driver_is_built_once(_app: Application) {
    let first = laracaptcha::driver(Some("turnstile")).await.unwrap();
    let second = laracaptcha::driver(Some("turnstile")).await.unwrap();

    assert!(Arc::ptr_eq(&first, &second));
}

#[laravel::test(app = app)]
async fn the_manager_answers_for_the_default_driver(_app: Application) {
    assert_eq!(laracaptcha::site_key().await.unwrap(), "turnstile-site-key");
    assert_eq!(
        laracaptcha::script_url().await.unwrap(),
        "https://challenges.cloudflare.com/turnstile/v0/api.js"
    );
    assert_eq!(laracaptcha::response_field().await.unwrap(), "cf-turnstile-response");
}

#[laravel::test(app = app)]
async fn each_provider_names_its_own_field(_app: Application) {
    assert_eq!(
        laracaptcha::driver(Some("recaptcha_v2"))
            .await
            .unwrap()
            .response_field(),
        "g-recaptcha-response"
    );
    assert_eq!(
        laracaptcha::driver(Some("recaptcha_v3"))
            .await
            .unwrap()
            .response_field(),
        "g-recaptcha-response"
    );
}

#[laravel::test(app = app)]
async fn verify_uses_the_default_driver(_app: Application) {
    let _http = client::fake().with("challenges.cloudflare.com/*", json!({ "success": true }));

    assert!(
        laracaptcha::verify("token", Some("203.0.113.7"))
            .await
            .unwrap()
            .passed()
    );
}

#[laravel::test(app = app)]
async fn props_give_the_front_end_what_the_widget_works_out(_app: Application) {
    let props = laracaptcha::props(None, Some("login")).await.unwrap();

    assert_eq!(props.provider, "turnstile");
    assert_eq!(props.site_key, "turnstile-site-key");
    assert_eq!(props.script, "https://challenges.cloudflare.com/turnstile/v0/api.js");
    assert_eq!(props.field, "cf-turnstile-response");
    assert_eq!(props.action.as_deref(), Some("login"));

    assert_eq!(
        serde_json::to_value(&props).unwrap(),
        json!({
            "provider": "turnstile",
            "siteKey": "turnstile-site-key",
            "script": "https://challenges.cloudflare.com/turnstile/v0/api.js",
            "field": "cf-turnstile-response",
            "action": "login",
        })
    );
}

#[laravel::test(app = app)]
async fn props_carry_no_action_unless_one_is_given(_app: Application) {
    assert_eq!(laracaptcha::props(None, None).await.unwrap().action, None);
}

#[laravel::test(app = app)]
async fn recaptcha_v3_props_put_the_site_key_in_the_script_and_default_the_action(_app: Application) {
    let props = laracaptcha::props(Some("recaptcha_v3"), None).await.unwrap();

    assert_eq!(
        props.script,
        "https://www.google.com/recaptcha/api.js?render=v3-site-key"
    );
    assert_eq!(props.action.as_deref(), Some("submit"));
}

#[laravel::test(app = app)]
async fn fake_passes_every_token_without_http(_app: Application) {
    let http = client::fake();
    let fake = laracaptcha::fake(true, None).await.unwrap();

    for driver in [None, Some("turnstile"), Some("recaptcha_v2"), Some("recaptcha_v3")] {
        let result = laracaptcha::driver(driver)
            .await
            .unwrap()
            .verify("anything", Some("203.0.113.7"))
            .await;

        assert!(result.passed());
    }

    assert_eq!(fake.attempts().len(), 4);
    assert_eq!(fake.attempts()[0].token, "anything");
    assert_eq!(fake.attempts()[0].ip.as_deref(), Some("203.0.113.7"));

    http.assert_nothing_sent();
}

#[laravel::test(app = app)]
async fn fake_can_refuse_every_token(_app: Application) {
    let fake = laracaptcha::fake(false, None).await.unwrap();

    let result = laracaptcha::verify("anything", None).await.unwrap();

    assert!(result.failed());
    assert_eq!(result.error_codes, vec!["fake-failure"]);
    assert_eq!(fake.attempts().len(), 1);
}

#[laravel::test(app = app)]
async fn fake_can_pass_with_a_score(_app: Application) {
    laracaptcha::fake(true, Some(0.9)).await.unwrap();

    assert_eq!(laracaptcha::verify("anything", None).await.unwrap().score, Some(0.9));
}

#[laravel::test(app = app)]
async fn fake_renders_no_script_and_a_fixed_field(_app: Application) {
    laracaptcha::fake(true, None).await.unwrap();

    assert_eq!(laracaptcha::script_url().await.unwrap(), "");
    assert_eq!(laracaptcha::site_key().await.unwrap(), "fake-site-key");
    assert_eq!(laracaptcha::response_field().await.unwrap(), "captcha-response");
    assert_eq!(laracaptcha::props(None, None).await.unwrap().script, "");
}

#[laravel::test(app = app)]
async fn fake_does_not_bind_tokens_to_an_action(_app: Application) {
    laracaptcha::fake(true, None).await.unwrap();

    assert!(
        laracaptcha::driver(None)
            .await
            .unwrap()
            .expecting_action(Some("login"))
            .is_none()
    );
}

struct Always;

#[async_trait]
impl CaptchaDriver for Always {
    fn name(&self) -> &str {
        "always"
    }

    async fn verify(&self, _token: &str, _ip: Option<&str>) -> VerificationResult {
        VerificationResult::new(true)
    }

    fn site_key(&self) -> String {
        "always-key".to_owned()
    }

    fn script_url(&self) -> String {
        "https://captcha.test/api.js".to_owned()
    }

    fn response_field(&self) -> String {
        "always-response".to_owned()
    }
}

fn extended() -> Application {
    common::configure()
        .with_providers(|providers| {
            providers.add(LaracaptchaServiceProvider::new().extend("always", || Always));
        })
        .create()
}

#[laravel::test(app = extended)]
async fn a_driver_of_your_own_can_be_registered_in_the_provider(_app: Application) {
    let driver = laracaptcha::driver(Some("always")).await.unwrap();

    assert_eq!(driver.name(), "always");
    assert!(driver.verify("token", None).await.passed());
}

#[laravel::test(app = app)]
async fn a_driver_of_your_own_can_be_registered_while_the_application_runs(_app: Application) {
    laracaptcha::extend("always", || Always).await.unwrap();

    assert_eq!(
        laracaptcha::driver(Some("always")).await.unwrap().site_key(),
        "always-key"
    );
    assert_eq!(
        laracaptcha::props(Some("always"), None).await.unwrap().field,
        "always-response"
    );
}

#[laravel::test(app = app)]
async fn fake_covers_the_drivers_you_registered(_app: Application) {
    laracaptcha::extend("always", || Always).await.unwrap();
    let fake = laracaptcha::fake(false, None).await.unwrap();

    assert!(
        laracaptcha::driver(Some("always"))
            .await
            .unwrap()
            .verify("token", None)
            .await
            .failed()
    );
    assert_eq!(fake.attempts().len(), 1);
}
