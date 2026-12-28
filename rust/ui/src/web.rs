//! The few things the screens ask from the web view itself

use wasm_bindgen::JsCast;

pub fn window() -> web_sys::Window {
    web_sys::window().expect("a page")
}

pub fn element(selector: &str) -> Option<web_sys::HtmlElement> {
    window().document()?.query_selector(selector).ok()??.dyn_into().ok()
}

pub async fn sleep(milliseconds: i32) {
    let done = js_sys::Promise::new(&mut |resolve, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, milliseconds);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(done).await;
}

pub fn now() -> f64 {
    js_sys::Date::now()
}

pub fn hour() -> u32 {
    js_sys::Date::new_0().get_hours()
}

/// A number from 0 up to, but not including, `below`
pub fn random(below: usize) -> usize {
    (js_sys::Math::random() * below as f64) as usize
}

pub fn width() -> u32 {
    window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or(412.0) as u32
}

pub fn height() -> f64 {
    window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(915.0)
}

pub fn address_number(name: &str) -> Option<usize> {
    let search = window().location().search().ok()?;
    search.trim_start_matches('?').split('&').find_map(|part| part.strip_prefix(name)?.strip_prefix('=')?.parse().ok())
}
