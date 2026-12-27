//! A browser's own way back: its button, a phone's edge. A page that is one address from
//! its first screen to its last is left by it, wherever in the program the user is; so
//! the page puts a place into the browser's history for each step the user goes in, and
//! goes back one in the program when the browser goes back one of those
//! (docs/decisions/0089). Nothing outside a browser, nor in a page an app shows, which
//! has the device's way back as the key for it (docs/decisions/0080).

/// Says how many steps in from its first screen the program is, whenever that may have
/// changed: the browser's history is made as deep.
pub fn deep(#[cfg_attr(not(target_arch = "wasm32"), expect(unused_variables))] depth: usize) {
    #[cfg(target_arch = "wasm32")]
    web::deep(depth);
}

/// Has `went` told when the browser has gone back, or forward, by itself: to a place
/// that is as many steps in as it is given. The program then goes back as far, and says
/// with [`deep`] where it ended up.
pub fn hear(
    #[cfg_attr(not(target_arch = "wasm32"), expect(unused_variables))] went: impl Fn(usize) + 'static,
) {
    #[cfg(target_arch = "wasm32")]
    web::hear(went);
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::Cell;

    use js_sys::{Object, Reflect};
    use wasm_bindgen::{JsValue, closure::Closure};

    use crate::js;

    /// Under this name a place in the history says how many steps in it is.
    const NAME: &str = "blitfin";

    thread_local! {
        /// How many steps in the browser's history is, by the last that was asked of it
        /// or heard from it: going back in it takes a moment, and is asked for once.
        static AT: Cell<Option<usize>> = const { Cell::new(None) };
    }

    /// The window and its history, in a browser of its own.
    fn history() -> Option<(JsValue, JsValue)> {
        let window: JsValue = web_sys::window()?.into();
        if js::part(&window, "blitfinApp").is_some() {
            return None;
        }
        let history = js::part(&window, "history")?;
        Some((window, history))
    }

    /// How many steps in the place is that has `state` on it, of `holder`: none, the
    /// place the page was come to.
    fn steps(holder: &JsValue) -> usize {
        Reflect::get(holder, &"state".into())
            .and_then(|state| Reflect::get(&state, &NAME.into()))
            .ok()
            .and_then(|steps| steps.as_f64())
            .map_or(0, |steps| steps as usize)
    }

    pub(super) fn deep(depth: usize) {
        let Some((_, history)) = history() else {
            return;
        };
        // A page loaded anew begins at its first screen, in a history that may be further.
        let at = AT.get().unwrap_or_else(|| steps(&history));
        for step in at + 1..=depth {
            let state = Object::new();
            js::set(&state, NAME, &JsValue::from(step as f64));
            js::call(&history, "pushState", &[state.into(), "".into()]);
        }
        if depth < at {
            js::call(&history, "go", &[JsValue::from(depth as f64 - at as f64)]);
        }
        AT.set(Some(depth));
    }

    pub(super) fn hear(went: impl Fn(usize) + 'static) {
        let Some((window, _)) = history() else {
            return;
        };
        let heard = Closure::<dyn Fn(JsValue)>::new(move |event: JsValue| {
            let to = steps(&event);
            AT.set(Some(to));
            went(to);
        });
        js::call(
            &window,
            "addEventListener",
            &["popstate".into(), heard.as_ref().clone()],
        );
        // For as long as the page is.
        heard.forget();
    }
}
