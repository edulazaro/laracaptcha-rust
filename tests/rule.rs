mod common;

use laracaptcha::rule::failure_context;
use laracaptcha::{Messages, VerificationResult};
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;

use common::{app, reusable};

const TURNSTILE: &str = "challenges.cloudflare.com/*";
const GOOGLE: &str = "www.google.com/*";

fn sign_up(token: &str) -> [(&'static str, &str); 2] {
    [("name", "Edu"), ("cf-turnstile-response", token)]
}

#[laravel::test(app = app)]
async fn a_valid_token_lets_the_form_through(app: Application) {
    let http = client::fake().with(TURNSTILE, json!({ "success": true }));

    app.post("/register")
        .form(sign_up("valid-token"))
        .await
        .assert_ok()
        .assert_see("registered Edu");

    http.assert_sent(|request| {
        request.data()["response"] == "valid-token" && request.data()["remoteip"] == "127.0.0.1"
    });
}

#[laravel::test(app = app)]
async fn a_refused_token_is_a_validation_error_on_the_field(app: Application) {
    let _http = client::fake().with(
        TURNSTILE,
        json!({ "success": false, "error-codes": ["invalid-input-response"] }),
    );

    app.post("/register")
        .from("/register")
        .form(sign_up("bad-token"))
        .await
        .assert_redirect_back_with_errors(&["cf-turnstile-response"]);
}

#[laravel::test(app = app)]
async fn the_visitor_is_told_the_coarse_reason_only(app: Application) {
    let _http = client::fake().with(
        TURNSTILE,
        json!({ "success": false, "error-codes": ["invalid-input-secret"] }),
    );

    app.post("/register")
        .json(json!({ "name": "Edu", "cf-turnstile-response": "bad-token" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[(
            "cf-turnstile-response",
            "The captcha verification failed. Please try again.",
        )]);
}

#[laravel::test(app = app)]
async fn an_empty_token_asks_for_the_challenge(app: Application) {
    let http = client::fake();

    app.post("/register")
        .json(json!({ "name": "Edu", "cf-turnstile-response": "" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["cf-turnstile-response"]);

    http.assert_nothing_sent();
}

#[laravel::test(app = app)]
async fn a_missing_token_is_refused_without_asking_the_provider(app: Application) {
    let http = client::fake();

    app.post("/register")
        .json(json!({ "name": "Edu" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["cf-turnstile-response"]);

    http.assert_nothing_sent();
}

#[laravel::test(app = app)]
async fn an_unreachable_provider_says_to_try_again_in_a_moment(app: Application) {
    let _http = client::fake().with(TURNSTILE, client::failed_connection());

    app.post("/register")
        .json(json!({ "name": "Edu", "cf-turnstile-response": "token" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("cf-turnstile-response", "could not be checked right now")]);
}

#[laravel::test(app = app)]
async fn an_outage_does_not_burn_a_valid_token(app: Application) {
    let http = client::fake().with(
        TURNSTILE,
        client::sequence()
            .push(client::failed_connection())
            .push(json!({ "success": true })),
    );

    let body = json!({ "name": "Edu", "cf-turnstile-response": "token" });

    app.post("/register").json(body.clone()).await.assert_unprocessable();
    app.post("/register").json(body).await.assert_ok();

    http.assert_sent_count(2);
}

#[laravel::test(app = app)]
async fn a_token_cannot_be_replayed(app: Application) {
    let http = client::fake().with(TURNSTILE, json!({ "success": true }));
    let body = json!({ "name": "Edu", "cf-turnstile-response": "replayed-token" });

    app.post("/register").json(body.clone()).await.assert_ok();

    app.post("/register")
        .json(body)
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("cf-turnstile-response", "already been used")]);

    http.assert_sent_count(1);
}

#[laravel::test(app = app)]
async fn a_refused_token_is_not_remembered_as_spent(app: Application) {
    let http = client::fake().with(
        TURNSTILE,
        client::sequence()
            .push(json!({ "success": false }))
            .push(json!({ "success": true })),
    );

    let body = json!({ "name": "Edu", "cf-turnstile-response": "token" });

    app.post("/register").json(body.clone()).await.assert_unprocessable();
    app.post("/register").json(body).await.assert_ok();

    http.assert_sent_count(2);
}

#[laravel::test(app = reusable)]
async fn replay_protection_can_be_switched_off(app: Application) {
    let http = client::fake().with(TURNSTILE, json!({ "success": true }));
    let body = json!({ "name": "Edu", "cf-turnstile-response": "reusable-token" });

    app.post("/register").json(body.clone()).await.assert_ok();
    app.post("/register").json(body).await.assert_ok();

    http.assert_sent_count(2);
}

#[laravel::test(app = app)]
async fn the_rule_can_target_a_specific_driver(app: Application) {
    let http = client::fake().with(GOOGLE, json!({ "success": true }));

    app.post("/contact")
        .json(json!({ "g-recaptcha-response": "valid-token" }))
        .await
        .assert_ok()
        .assert_see("sent");

    http.assert_sent(|request| request.data()["secret"] == "v2-secret");
}

#[laravel::test(app = app)]
async fn a_token_minted_for_another_action_is_refused(app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "score": 0.9, "action": "newsletter" }));

    app.post("/order")
        .json(json!({ "g-recaptcha-response": "token" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["g-recaptcha-response"]);
}

#[laravel::test(app = app)]
async fn a_token_minted_for_the_action_passes(app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "score": 0.9, "action": "checkout" }));

    app.post("/order")
        .json(json!({ "g-recaptcha-response": "token" }))
        .await
        .assert_ok()
        .assert_see("ordered");
}

#[laravel::test(app = app)]
async fn a_low_scoring_token_is_refused(app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "score": 0.1, "action": "checkout" }));

    app.post("/order")
        .json(json!({ "g-recaptcha-response": "token" }))
        .await
        .assert_unprocessable();
}

#[laravel::test(app = app)]
async fn fake_makes_the_rule_pass_without_http(app: Application) {
    let http = client::fake();
    let fake = laracaptcha::fake(true, None).await.unwrap();

    app.post("/register").form(sign_up("anything")).await.assert_ok();

    assert_eq!(fake.attempts().len(), 1);
    assert_eq!(fake.attempts()[0].token, "anything");
    http.assert_nothing_sent();
}

#[laravel::test(app = app)]
async fn a_faked_refusal_fails_the_rule(app: Application) {
    laracaptcha::fake(false, None).await.unwrap();

    app.post("/register")
        .json(json!({ "name": "Edu", "cf-turnstile-response": "anything" }))
        .await
        .assert_unprocessable();
}

fn messages_app() -> Application {
    common::configure()
        .with_config(|config, _| {
            config.section_mut::<laracaptcha::LaracaptchaConfig>().messages = Messages::spanish();
        })
        .create()
}

#[laravel::test(app = messages_app)]
async fn the_messages_are_configuration(app: Application) {
    let _http = client::fake().with(TURNSTILE, json!({ "success": false }));

    app.post("/register")
        .json(json!({ "name": "Edu", "cf-turnstile-response": "token" }))
        .await
        .assert_invalid_messages(&[("cf-turnstile-response", "La verificación del captcha ha fallado")]);
}

#[test]
fn the_log_line_carries_the_providers_reason() {
    let mut result = VerificationResult::failure("invalid-input-secret");

    result.raw.insert("hostname".to_owned(), json!("example.com"));

    assert_eq!(
        failure_context("turnstile", &result, Some("203.0.113.7")),
        json!({
            "driver": "turnstile",
            "errors": ["invalid-input-secret"],
            "ip": "203.0.113.7",
            "hostname": "example.com",
        })
    );
}

#[test]
fn a_refusal_with_no_codes_still_says_so() {
    let context = failure_context("turnstile", &VerificationResult::new(false), None);

    assert_eq!(context, json!({ "driver": "turnstile", "errors": ["none-reported"] }));
}

#[test]
fn the_score_is_logged_when_there_is_one() {
    let mut result = VerificationResult::new(false).refused("low-score");

    result.score = Some(0.2);

    assert_eq!(failure_context("recaptcha_v3", &result, None)["score"], json!(0.2));
}
