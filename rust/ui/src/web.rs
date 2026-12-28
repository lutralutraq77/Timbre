//! The few things the screens ask from the web view itself

use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// Built for a computer, not for a phone
pub const COMPUTER: bool = cfg!(feature = "computer");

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

pub enum Step {
    Down,
    Up,
    First,
    Last,
}

/// Moves the keyboard through a menu, round and round
pub fn walk(selector: &str, step: Step) {
    let Some(page) = window().document() else { return };
    let Ok(all) = page.query_selector_all(selector) else { return };
    let all: Vec<web_sys::HtmlElement> = (0..all.length()).filter_map(|at| all.item(at)?.dyn_into().ok()).filter(|item: &web_sys::HtmlElement| item.offset_height() > 0).collect();
    let here = page.active_element().and_then(|on| all.iter().position(|item| **item == on));
    let next = match (step, here) {
        (Step::First, _) | (Step::Down, None) => 0,
        (Step::Last, _) | (Step::Up, None) => all.len().saturating_sub(1),
        (Step::Down, Some(at)) => (at + 1) % all.len(),
        (Step::Up, Some(at)) => (at + all.len() - 1) % all.len(),
    };
    if let Some(item) = all.get(next) {
        let _ = item.focus();
    }
}

/// The number of the element at this height, or how many there are
pub fn row_at(selector: &str, y: f64) -> usize {
    let Some(all) = window().document().and_then(|page| page.query_selector_all(selector).ok()) else { return 0 };
    let here = |at: &u32| all.item(*at).and_then(|node| node.dyn_into::<web_sys::Element>().ok()).is_some_and(|element| {
        let area = element.get_bounding_client_rect();
        (area.top()..area.bottom()).contains(&y)
    });
    (0..all.length()).find(here).unwrap_or(all.length()) as usize
}

/// Puts the keyboard on the first or last of these elements. False if there is none.
pub fn focus_one(selector: &str, last: bool) -> bool {
    let Some(all) = window().document().and_then(|page| page.query_selector_all(selector).ok()) else { return false };
    let one = if last { all.item(all.length().saturating_sub(1)) } else { all.item(0) };
    one.and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok()).is_some_and(|element| element.focus().is_ok())
}

/// Between which of these elements a height on the screen is: 0 is above the first one
pub fn gap_at(selector: &str, y: f64) -> usize {
    let Some(all) = window().document().and_then(|page| page.query_selector_all(selector).ok()) else { return 0 };
    let below = |at: &u32| all.item(*at).and_then(|node| node.dyn_into::<web_sys::Element>().ok()).is_some_and(|element| {
        let area = element.get_bounding_client_rect();
        y < area.top() + area.height() / 2.0
    });
    (0..all.length()).find(below).unwrap_or(all.length()) as usize
}

/// The number of the first element that isn't scrolled out at the top
pub fn first_in_view(selector: &str) -> usize {
    let Some(all) = window().document().and_then(|page| page.query_selector_all(selector).ok()) else { return 0 };
    let shown = |at: &u32| all.item(*at).and_then(|node| node.dyn_into::<web_sys::Element>().ok()).is_some_and(|element| element.get_bounding_client_rect().bottom() > 0.0);
    (0..all.length()).find(shown).unwrap_or(0) as usize
}

pub fn width() -> u32 {
    window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or(412.0) as u32
}

pub fn height() -> f64 {
    window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(915.0)
}

#[cfg(feature = "made-up")]
pub fn address_number(name: &str) -> Option<usize> {
    let search = window().location().search().ok()?;
    search.trim_start_matches('?').split('&').find_map(|part| part.strip_prefix(name)?.strip_prefix('=')?.parse().ok())
}

// The core of the app, which Android puts on the page as `TimbreCore`. Its answers begin with "=", or with "!" and what went wrong.

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = TimbreCore, js_name = tell)]
    fn core_tell(name: &str, about: &str) -> String;
    #[wasm_bindgen(js_namespace = TimbreCore, js_name = ask)]
    fn core_ask(number: u32, name: &str, about: &str);
}

thread_local! {
    #[cfg(feature = "made-up")]
    static HAS_CORE: bool = js_sys::Reflect::has(&window(), &JsValue::from_str("TimbreCore")).unwrap_or(false);
    static QUESTIONS: RefCell<(u32, HashMap<u32, js_sys::Function>)> = RefCell::default();
}

/// Without it, in a browser, the screens show made-up music
#[cfg(feature = "made-up")]
pub fn has_core() -> bool {
    HAS_CORE.with(|has| *has)
}
#[cfg(not(feature = "made-up"))]
pub const fn has_core() -> bool {
    true
}

fn answer(text: String) -> Result<String, String> {
    match text.strip_prefix('=') {
        Some(good) => Ok(good.into()),
        None => Err(text.trim_start_matches('!').into()),
    }
}

/// For what the core answers at once
pub fn tell(name: &str, about: &str) -> Result<String, String> {
    answer(core_tell(name, about))
}

/// For what takes a while. The core answers through `timbreAnswer(number, text)`.
pub async fn ask(name: &str, about: &str) -> Result<String, String> {
    let done = js_sys::Promise::new(&mut |resolve, _| {
        let number = QUESTIONS.with_borrow_mut(|questions| {
            questions.0 += 1;
            questions.1.insert(questions.0, resolve);
            questions.0
        });
        core_ask(number, name, about);
    });
    let text = wasm_bindgen_futures::JsFuture::from(done).await.ok().and_then(|text| text.as_string());
    answer(text.unwrap_or("!Timbre did not answer.".into()))
}

pub fn listen_for_answers() {
    let hear = Closure::<dyn Fn(u32, JsValue)>::new(|number: u32, text: JsValue| {
        if let Some(resolve) = QUESTIONS.with_borrow_mut(|questions| questions.1.remove(&number)) {
            let _ = resolve.call1(&JsValue::NULL, &text);
        }
    });
    let _ = js_sys::Reflect::set(&window(), &JsValue::from_str("timbreAnswer"), hear.as_ref());
    hear.forget();
}
