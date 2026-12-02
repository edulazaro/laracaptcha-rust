mod common;

use laracaptcha::{LaracaptchaConfig, Messages};
use laravel::testing::prelude::*;

use common::{bare, from_env};

fn config() -> LaracaptchaConfig {
    laracaptcha::support::config()
}

#[laravel::test(app = bare)]
async fn the_defaults_are_the_ones_of_the_php_package(_app: Application) {
    let config = config();

    assert_eq!(config.default, "turnstile");
    assert!(config.prevent_reuse);
    assert_eq!(config.reuse_ttl, 5);
    assert!(!config.log_failures);
    assert_eq!(config.timeout, 5);
    assert!(config.hostnames.is_empty());
    assert_eq!(config.drivers.turnstile.key, "");
    assert_eq!(config.drivers.turnstile.secret, "");
    assert_eq!(config.drivers.recaptcha_v3.min_score, 0.5);
    assert_eq!(config.messages, Messages::default());
}

#[laravel::test(app = from_env)]
async fn every_key_reads_the_variable_php_reads(_app: Application) {
    let config = config();

    assert_eq!(config.default, "recaptcha_v2");
    assert!(!config.prevent_reuse);
    assert!(config.log_failures);
    assert_eq!(config.hostnames, vec!["example.com", "www.example.com"]);
    assert_eq!(config.drivers.turnstile.key, "ts-key");
    assert_eq!(config.drivers.turnstile.secret, "ts-secret");
    assert_eq!(config.drivers.recaptcha_v2.key, "rc-key");
    assert_eq!(config.drivers.recaptcha_v2.secret, "rc-secret");
    assert_eq!(config.drivers.recaptcha_v3.min_score, 0.8);
}

#[laravel::test(app = from_env)]
async fn recaptcha_v3_falls_back_to_the_recaptcha_variables(_app: Application) {
    let config = config();

    assert_eq!(config.drivers.recaptcha_v3.key, "rc-key");
    assert_eq!(config.drivers.recaptcha_v3.secret, "v3-own-secret");
}
