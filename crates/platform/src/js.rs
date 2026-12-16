//! Reaching into a page by name, for what a browser has that the bindings do not: they keep
//! the wake lock and the media session behind a flag for what is unfinished.

use js_sys::{Function, Reflect};
use wasm_bindgen::{JsCast, JsValue};

/// What `on` has under `name`, where that is an object.
pub(crate) fn part(on: &JsValue, name: &str) -> Option<JsValue> {
    Reflect::get(on, &name.into())
        .ok()
        .filter(JsValue::is_object)
}

/// Calls a method by name. `None` where there is none, and when it throws.
pub(crate) fn call(on: &JsValue, method: &str, with: &[JsValue]) -> Option<JsValue> {
    let method: Function = Reflect::get(on, &method.into()).ok()?.dyn_into().ok()?;
    method.apply(on, &with.iter().collect()).ok()
}

pub(crate) fn set(on: &JsValue, name: &str, to: &JsValue) {
    let _ = Reflect::set(on, &name.into(), to);
}
