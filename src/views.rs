//! The MiniJinja function `laracaptcha_widget()`, the equivalent of the `<x-laracaptcha::widget />`
//! Blade component.

use laravel::view::minijinja::value::{Kwargs, Rest};
use laravel::view::minijinja::{Environment, Error, ErrorKind, State, Value, value::ValueKind};

use crate::manager::CaptchaManager;
use crate::widget::{Widget, loader};

const ARGUMENTS: [&str; 6] = ["driver", "action", "theme", "size", "language", "defer"];
const LOADED: &str = "laracaptcha-loader";

/// Register `laracaptcha_widget()` in a MiniJinja environment.
pub fn register(environment: &mut Environment<'static>, manager: CaptchaManager) {
    environment.add_function(
        "laracaptcha_widget",
        move |state: &State, args: Rest<Value>, kwargs: Kwargs| widget(&manager, state, &args, &kwargs),
    );
}

/// `{{ laracaptcha_widget(action='register', theme='dark', defer=true, class='mb-4') }}`: the
/// arguments of the component, by name (`driver`, `action`, `theme`, `size`, `language`, `defer`)
/// or by position in that order. Any other argument becomes an attribute of the element. The loader
/// script follows the first widget of a page and is not repeated for the next ones.
fn widget(manager: &CaptchaManager, state: &State, args: &[Value], kwargs: &Kwargs) -> Result<Value, Error> {
    let mut widget = Widget {
        driver: text(args, 0, kwargs, "driver")?,
        action: text(args, 1, kwargs, "action")?,
        theme: text(args, 2, kwargs, "theme")?,
        size: text(args, 3, kwargs, "size")?,
        language: text(args, 4, kwargs, "language")?,
        defer: flag(args, 5, kwargs, "defer")?,
        attributes: Vec::new(),
    };

    let names: Vec<String> = kwargs
        .args()
        .filter(|name| !ARGUMENTS.contains(name))
        .map(str::to_owned)
        .collect();

    for name in names {
        let value: Value = kwargs.get(&name)?;

        match value.kind() {
            ValueKind::Undefined | ValueKind::None => {}
            ValueKind::Bool if value.is_true() => widget.attributes.push((name, String::new())),
            ValueKind::Bool => {}
            _ => widget.attributes.push((name, value.to_string())),
        }
    }

    let captcha = manager
        .driver(widget.driver.as_deref())
        .map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))?;

    let mut html = widget.markup(captcha.as_ref());

    if !html.is_empty() && state.get_temp(LOADED).is_none() {
        state.set_temp(LOADED, Value::from(true));
        html.push('\n');
        html.push_str(&loader());
    }

    Ok(Value::from_safe_string(html))
}

fn argument(args: &[Value], position: usize, kwargs: &Kwargs, name: &str) -> Result<Option<Value>, Error> {
    let by_name: Option<Value> = kwargs.get(name)?;

    Ok(args
        .get(position)
        .cloned()
        .or(by_name)
        .filter(|value| !value.is_none() && !value.is_undefined()))
}

fn text(args: &[Value], position: usize, kwargs: &Kwargs, name: &str) -> Result<Option<String>, Error> {
    match argument(args, position, kwargs, name)? {
        None => Ok(None),
        Some(value) => match value.as_str() {
            Some(text) => Ok(Some(text.to_owned())),
            None => Err(Error::new(
                ErrorKind::InvalidOperation,
                format!("`{name}` must be a string"),
            )),
        },
    }
}

fn flag(args: &[Value], position: usize, kwargs: &Kwargs, name: &str) -> Result<bool, Error> {
    Ok(argument(args, position, kwargs, name)?.is_some_and(|value| value.is_true()))
}
