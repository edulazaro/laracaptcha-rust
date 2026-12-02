#![allow(dead_code)]

use laracaptcha::{Captcha, LaracaptchaConfig, LaracaptchaServiceProvider};
use laravel::container::Registrar;
use laravel::foundation::{ApplicationBuilder, ServiceProvider};
use laravel::http::{IntoResponse, Response};
use laravel::routing::Router;
use laravel::testing::prelude::*;
use laravel::validation::{Valid, Validate};
use laravel::view::view;

/// Serves the tests' routes.
pub struct Routes(pub fn(&mut Router));

impl ServiceProvider for Routes {
    fn register(&self, app: &mut Registrar) {
        app.routing().web(self.0);
    }
}

/// The form of a sign up guarded by Turnstile, the default driver.
#[derive(serde::Deserialize, Validate)]
#[validate(anyone)]
pub struct SignUp {
    #[validate(required)]
    pub name: String,
    #[serde(rename = "cf-turnstile-response", default)]
    #[validate(required, Captcha::new())]
    pub captcha: String,
}

/// The form of an order guarded by reCAPTCHA v3, bound to the `checkout` action.
#[derive(serde::Deserialize, Validate)]
#[validate(anyone)]
pub struct Order {
    #[serde(rename = "g-recaptcha-response", default)]
    #[validate(required, Captcha::make(Some("recaptcha_v3"), Some("checkout")))]
    pub captcha: String,
}

/// The form of a contact message guarded by reCAPTCHA v2.
#[derive(serde::Deserialize, Validate)]
#[validate(anyone)]
pub struct Contact {
    #[serde(rename = "g-recaptcha-response", default)]
    #[validate(required, Captcha::make(Some("recaptcha_v2"), None))]
    pub captcha: String,
}

async fn register_page() -> laravel::Result<laravel::view::Html> {
    view("t::register", ()).render()
}

async fn register(Valid(form): Valid<SignUp>) -> String {
    format!("registered {}", form.name)
}

async fn order(Valid(_form): Valid<Order>) -> String {
    "ordered".to_owned()
}

async fn contact(Valid(_form): Valid<Contact>) -> String {
    "sent".to_owned()
}

async fn widgets() -> laravel::Result<laravel::view::Html> {
    view("t::widgets", ()).render()
}

async fn widget_v3() -> laravel::Result<laravel::view::Html> {
    view("t::v3", ()).render()
}

async fn accepted() -> Response {
    "ok".into_response()
}

/// The routes of the application most tests use.
pub fn routes(route: &mut Router) {
    route.get("/register", register_page);
    route.post("/register", register);
    route.post("/order", order);
    route.post("/contact", contact);
    route.get("/widgets", widgets);
    route.get("/v3", widget_v3);
    route.get("/ok", accepted);
}

/// An application with the three drivers configured, Turnstile the default and the cache in memory.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_URL", "https://example.com"), ("CACHE_STORE", "memory")])
        .with_providers(|providers| {
            providers.add(LaracaptchaServiceProvider::new());
            providers.add(Routes(routes));
        })
        .with_views(|views, _| {
            views.namespace("t", "tests/views");
        })
        .with_config(|config, _| {
            let captcha = config.section_mut::<LaracaptchaConfig>();

            captcha.default = "turnstile".to_owned();
            captcha.drivers.turnstile.key = "turnstile-site-key".to_owned();
            captcha.drivers.turnstile.secret = "turnstile-secret".to_owned();
            captcha.drivers.recaptcha_v2.key = "v2-site-key".to_owned();
            captcha.drivers.recaptcha_v2.secret = "v2-secret".to_owned();
            captcha.drivers.recaptcha_v3.key = "v3-site-key".to_owned();
            captcha.drivers.recaptcha_v3.secret = "v3-secret".to_owned();
            captcha.drivers.recaptcha_v3.min_score = 0.5;
        })
}

pub fn app() -> Application {
    configure().create()
}

/// An application that checks the hostname of every token.
pub fn hostnames() -> Application {
    configure()
        .with_config(|config, _| {
            config.section_mut::<LaracaptchaConfig>().hostnames =
                vec!["example.com".to_owned(), "www.example.com".to_owned()];
        })
        .create()
}

/// An application that does not remember spent tokens.
pub fn reusable() -> Application {
    configure()
        .with_config(|config, _| {
            config.section_mut::<LaracaptchaConfig>().prevent_reuse = false;
        })
        .create()
}

/// An application whose default driver is reCAPTCHA v3.
pub fn v3() -> Application {
    configure()
        .with_config(|config, _| {
            config.section_mut::<LaracaptchaConfig>().default = "recaptcha_v3".to_owned();
        })
        .create()
}

/// An application that wants a v3 score of 0.7 or more.
pub fn strict() -> Application {
    configure()
        .with_config(|config, _| {
            config.section_mut::<LaracaptchaConfig>().drivers.recaptcha_v3.min_score = 0.7;
        })
        .create()
}

/// An application configured from the environment alone, as in `.env`.
pub fn from_env() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_URL", "https://example.com"),
            ("CACHE_STORE", "memory"),
            ("CAPTCHA_DRIVER", "recaptcha_v2"),
            ("CAPTCHA_PREVENT_REUSE", "false"),
            ("CAPTCHA_LOG_FAILURES", "true"),
            ("CAPTCHA_HOSTNAMES", "example.com, www.example.com,"),
            ("TURNSTILE_KEY", "ts-key"),
            ("TURNSTILE_SECRET", "ts-secret"),
            ("RECAPTCHA_KEY", "rc-key"),
            ("RECAPTCHA_SECRET", "rc-secret"),
            ("RECAPTCHA_V3_SECRET", "v3-own-secret"),
            ("RECAPTCHA_V3_MIN_SCORE", "0.8"),
        ])
        .with_providers(|providers| {
            providers.add(LaracaptchaServiceProvider::new());
        })
        .create()
}

/// An application with nothing in the environment.
pub fn bare() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_URL", "https://example.com"), ("CACHE_STORE", "memory")])
        .with_providers(|providers| {
            providers.add(LaracaptchaServiceProvider::new());
        })
        .create()
}
