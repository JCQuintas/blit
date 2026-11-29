//! Minimal reproduction for the upstream report (docs/upstream/): a transparent GPUI window on
//! the web. The host page (transparent.html) has a striped CSS background. With a transparent
//! window and a root element that paints no background, the stripes should show through the
//! canvas everywhere except under the one box GPUI paints.
//!
//! `?backend=webgl` forces the WebGL2 renderer; the default is WebGPU with WebGL2 fallback.
#![no_main]

use gpui::{App, Context, Window, WindowBackgroundAppearance, WindowOptions, div, prelude::*, rgb};
use std::borrow::Cow;
use wasm_bindgen::prelude::*;

struct Repro;

impl Render for Repro {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // No background on the root element.
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .p_4()
                    .rounded_md()
                    .bg(rgb(0x2563eb))
                    .text_color(gpui::white())
                    .child("GPUI content"),
            )
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    gpui_platform::web_init();
    let search = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default();
    let backend = if search.contains("backend=webgl") {
        gpui_platform::WebBackendPreference::WebGl
    } else {
        gpui_platform::WebBackendPreference::Auto
    };
    gpui_platform::application_with_web_backend(backend).run(|cx: &mut App| {
        let font = include_bytes!("../.zed/assets/fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf");
        cx.text_system()
            .add_fonts(vec![Cow::Borrowed(font.as_slice())])
            .expect("registering the font");
        cx.open_window(
            WindowOptions {
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            |_, cx| cx.new(|_| Repro),
        )
        .expect("opening the GPUI window");
    });
}
