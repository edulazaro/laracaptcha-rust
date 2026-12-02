mod common;

use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;

use common::{app, hostnames, strict};

const TURNSTILE: &str = "challenges.cloudflare.com/*";
const GOOGLE: &str = "www.google.com/*";

async fn verify(driver: &str, token: &str) -> laracaptcha::VerificationResult {
    laracaptcha::driver(Some(driver))
        .await
        .unwrap()
        .verify(token, None)
        .await
}

#[laravel::test(app = app)]
async fn turnstile_passes_a_good_token(_app: Application) {
    let http = client::fake().with(TURNSTILE, json!({ "success": true }));

    let result = verify("turnstile", "good").await;

    assert!(result.passed());
    assert!(result.error_codes.is_empty());
    assert_eq!(result.score, None);

    http.assert_sent(|request| request.url() == "https://challenges.cloudflare.com/turnstile/v0/siteverify");
}

#[laravel::test(app = app)]
async fn turnstile_posts_the_secret_the_token_and_the_ip_as_a_form(_app: Application) {
    let http = client::fake().with(TURNSTILE, json!({ "success": true }));

    laracaptcha::driver(Some("turnstile"))
        .await
        .unwrap()
        .verify("the-token", Some("203.0.113.7"))
        .await;

    http.assert_sent(|request| {
        request.has_header("content-type", "application/x-www-form-urlencoded")
            && request.data()
                == json!({ "secret": "turnstile-secret", "response": "the-token", "remoteip": "203.0.113.7" })
    });
}

#[laravel::test(app = app)]
async fn the_ip_is_left_out_when_there_is_none(_app: Application) {
    let http = client::fake().with(TURNSTILE, json!({ "success": true }));

    verify("turnstile", "the-token").await;

    http.assert_sent(|request| request.data().get("remoteip").is_none());
}

#[laravel::test(app = app)]
async fn turnstile_fails_a_refused_token_with_the_providers_codes(_app: Application) {
    let _http = client::fake().with(
        TURNSTILE,
        json!({ "success": false, "error-codes": ["invalid-input-response"], "hostname": "example.com" }),
    );

    let result = verify("turnstile", "bad").await;

    assert!(result.failed());
    assert_eq!(result.error_codes, vec!["invalid-input-response"]);
    assert_eq!(result.raw["hostname"], "example.com");
}

#[laravel::test(app = app)]
async fn turnstile_fails_closed_when_the_reply_is_not_json(_app: Application) {
    let _http = client::fake().with(TURNSTILE, "<html>Bad gateway</html>");

    let result = verify("turnstile", "token").await;

    assert!(result.failed());
    assert!(result.error_codes.is_empty());
}

#[laravel::test(app = app)]
async fn turnstile_fails_closed_when_the_provider_is_unreachable(_app: Application) {
    let _http = client::fake().with(TURNSTILE, client::failed_connection());

    let result = verify("turnstile", "token").await;

    assert!(result.failed());
    assert_eq!(result.error_codes, vec!["unreachable"]);
}

#[laravel::test(app = app)]
async fn turnstile_fails_a_server_error_even_with_a_success_payload_missing(_app: Application) {
    let _http = client::fake().with(
        TURNSTILE,
        client::response().status(500).json(json!({ "error": "boom" })),
    );

    assert!(verify("turnstile", "token").await.failed());
}

#[laravel::test(app = app)]
async fn turnstile_without_an_expected_action_accepts_any(_app: Application) {
    let _http = client::fake().with(TURNSTILE, json!({ "success": true, "action": "anything" }));

    assert!(verify("turnstile", "token").await.passed());
}

#[laravel::test(app = app)]
async fn turnstile_accepts_the_action_it_was_minted_for(_app: Application) {
    let _http = client::fake().with(TURNSTILE, json!({ "success": true, "action": "login" }));

    let driver = laracaptcha::driver(Some("turnstile")).await.unwrap();
    let bound = driver.expecting_action(Some("login")).unwrap();

    assert!(bound.verify("token", None).await.passed());
}

#[laravel::test(app = app)]
async fn turnstile_refuses_a_token_minted_for_another_action(_app: Application) {
    let _http = client::fake().with(TURNSTILE, json!({ "success": true, "action": "newsletter" }));

    let driver = laracaptcha::driver(Some("turnstile")).await.unwrap();
    let result = driver
        .expecting_action(Some("login"))
        .unwrap()
        .verify("token", None)
        .await;

    assert!(result.failed());
    assert_eq!(result.error_codes, vec!["action-mismatch"]);
}

#[laravel::test(app = app)]
async fn turnstile_refuses_a_response_with_no_action_when_one_is_expected(_app: Application) {
    let _http = client::fake().with(TURNSTILE, json!({ "success": true }));

    let driver = laracaptcha::driver(Some("turnstile")).await.unwrap();
    let result = driver
        .expecting_action(Some("login"))
        .unwrap()
        .verify("token", None)
        .await;

    assert_eq!(result.error_codes, vec!["action-mismatch"]);
}

#[laravel::test(app = app)]
async fn expecting_an_action_does_not_leak_into_the_shared_driver(_app: Application) {
    let _http = client::fake().with(TURNSTILE, json!({ "success": true, "action": "other" }));

    let driver = laracaptcha::driver(Some("turnstile")).await.unwrap();
    let _bound = driver.expecting_action(Some("login")).unwrap();

    assert!(driver.verify("token", None).await.passed());
}

#[laravel::test(app = hostnames)]
async fn a_token_solved_on_a_listed_hostname_passes(_app: Application) {
    let _http = client::fake().with(TURNSTILE, json!({ "success": true, "hostname": "WWW.Example.com" }));

    assert!(verify("turnstile", "token").await.passed());
}

#[laravel::test(app = hostnames)]
async fn a_token_solved_elsewhere_is_refused(_app: Application) {
    let _http = client::fake().with(TURNSTILE, json!({ "success": true, "hostname": "evil.test" }));

    let result = verify("turnstile", "token").await;

    assert!(result.failed());
    assert_eq!(result.error_codes, vec!["hostname-mismatch"]);
}

#[laravel::test(app = hostnames)]
async fn a_response_naming_no_hostname_fails_closed(_app: Application) {
    let _http = client::fake().with(TURNSTILE, json!({ "success": true }));

    assert_eq!(
        verify("turnstile", "token").await.error_codes,
        vec!["hostname-mismatch"]
    );
}

#[laravel::test(app = hostnames)]
async fn the_hostname_applies_to_recaptcha_too(_app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "hostname": "evil.test" }));

    assert_eq!(
        verify("recaptcha_v2", "token").await.error_codes,
        vec!["hostname-mismatch"]
    );
}

#[laravel::test(app = hostnames)]
async fn a_refusal_is_not_given_a_hostname_code_on_top(_app: Application) {
    let _http = client::fake().with(
        TURNSTILE,
        json!({ "success": false, "error-codes": ["timeout-or-duplicate"], "hostname": "evil.test" }),
    );

    assert_eq!(
        verify("turnstile", "token").await.error_codes,
        vec!["timeout-or-duplicate"]
    );
}

#[laravel::test(app = app)]
async fn recaptcha_v2_passes_and_posts_to_googles_endpoint(_app: Application) {
    let http = client::fake().with(GOOGLE, json!({ "success": true }));

    assert!(verify("recaptcha_v2", "good").await.passed());

    http.assert_sent(|request| {
        request.url() == "https://www.google.com/recaptcha/api/siteverify"
            && request.data() == json!({ "secret": "v2-secret", "response": "good" })
    });
}

#[laravel::test(app = app)]
async fn recaptcha_v2_fails_a_refused_token(_app: Application) {
    let _http = client::fake().with(
        GOOGLE,
        json!({ "success": false, "error-codes": ["invalid-input-secret"] }),
    );

    let result = verify("recaptcha_v2", "bad").await;

    assert!(result.failed());
    assert_eq!(result.error_codes, vec!["invalid-input-secret"]);
}

#[laravel::test(app = app)]
async fn recaptcha_v2_carries_the_score_without_weighing_it(_app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "score": 0.1 }));

    let result = verify("recaptcha_v2", "token").await;

    assert!(result.passed());
    assert_eq!(result.score, Some(0.1));
}

#[laravel::test(app = app)]
async fn recaptcha_v2_fails_closed_when_google_is_unreachable(_app: Application) {
    let _http = client::fake().with(GOOGLE, client::failed_connection());

    assert_eq!(verify("recaptcha_v2", "token").await.error_codes, vec!["unreachable"]);
}

#[laravel::test(app = app)]
async fn recaptcha_v2_ignores_the_action(_app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "action": "other" }));

    assert!(
        laracaptcha::driver(Some("recaptcha_v2"))
            .await
            .unwrap()
            .expecting_action(Some("login"))
            .is_none()
    );
    assert!(verify("recaptcha_v2", "token").await.passed());
}

#[laravel::test(app = app)]
async fn recaptcha_v3_passes_a_score_above_the_threshold(_app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "score": 0.9, "action": "submit" }));

    let result = verify("recaptcha_v3", "token").await;

    assert!(result.passed());
    assert_eq!(result.score, Some(0.9));
}

#[laravel::test(app = app)]
async fn recaptcha_v3_passes_a_score_exactly_on_the_threshold(_app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "score": 0.5 }));

    assert!(verify("recaptcha_v3", "token").await.passed());
}

#[laravel::test(app = app)]
async fn recaptcha_v3_fails_a_score_below_the_threshold_though_google_says_success(_app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "score": 0.3 }));

    let result = verify("recaptcha_v3", "token").await;

    assert!(result.failed());
    assert_eq!(result.score, Some(0.3));
    assert_eq!(result.error_codes, vec!["low-score"]);
}

#[laravel::test(app = strict)]
async fn recaptcha_v3_takes_its_threshold_from_the_configuration(_app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "score": 0.6 }));

    let result = verify("recaptcha_v3", "token").await;

    assert_eq!(result.error_codes, vec!["low-score"]);
}

#[laravel::test(app = app)]
async fn recaptcha_v3_without_a_score_passes_on_the_providers_word(_app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true }));

    assert!(verify("recaptcha_v3", "token").await.passed());
}

#[laravel::test(app = app)]
async fn recaptcha_v3_does_not_judge_a_refused_token_again(_app: Application) {
    let _http = client::fake().with(
        GOOGLE,
        json!({ "success": false, "score": 0.1, "error-codes": ["timeout-or-duplicate"] }),
    );

    assert_eq!(
        verify("recaptcha_v3", "token").await.error_codes,
        vec!["timeout-or-duplicate"]
    );
}

#[laravel::test(app = app)]
async fn recaptcha_v3_accepts_the_action_it_was_minted_for(_app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "score": 0.9, "action": "register" }));

    let driver = laracaptcha::driver(Some("recaptcha_v3")).await.unwrap();

    assert!(
        driver
            .expecting_action(Some("register"))
            .unwrap()
            .verify("token", None)
            .await
            .passed()
    );
}

#[laravel::test(app = app)]
async fn recaptcha_v3_refuses_a_token_minted_for_another_action(_app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "score": 0.9, "action": "newsletter" }));

    let driver = laracaptcha::driver(Some("recaptcha_v3")).await.unwrap();
    let result = driver
        .expecting_action(Some("register"))
        .unwrap()
        .verify("token", None)
        .await;

    assert!(result.failed());
    assert_eq!(result.error_codes, vec!["action-mismatch"]);
    assert_eq!(result.score, Some(0.9));
}

#[laravel::test(app = app)]
async fn recaptcha_v3_refuses_a_response_with_no_action_when_one_is_expected(_app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "score": 0.9 }));

    let driver = laracaptcha::driver(Some("recaptcha_v3")).await.unwrap();

    assert_eq!(
        driver
            .expecting_action(Some("register"))
            .unwrap()
            .verify("token", None)
            .await
            .error_codes,
        vec!["action-mismatch"]
    );
}

#[laravel::test(app = app)]
async fn the_action_is_checked_before_the_score(_app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "score": 0.1, "action": "other" }));

    let driver = laracaptcha::driver(Some("recaptcha_v3")).await.unwrap();

    assert_eq!(
        driver
            .expecting_action(Some("register"))
            .unwrap()
            .verify("token", None)
            .await
            .error_codes,
        vec!["action-mismatch"]
    );
}

#[laravel::test(app = app)]
async fn recaptcha_v3_without_an_expected_action_accepts_any(_app: Application) {
    let _http = client::fake().with(GOOGLE, json!({ "success": true, "score": 0.9, "action": "whatever" }));

    assert!(verify("recaptcha_v3", "token").await.passed());
}
