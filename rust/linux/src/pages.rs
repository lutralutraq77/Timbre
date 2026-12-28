//! The web view with the screens. It opens nothing but the files that come with Timbre.

use crate::bridge::Bridge;
use crate::covers;
use crate::movein::COVERS;
use gtk::{gdk, gio, glib, prelude::*};
use std::path::PathBuf;
use std::rc::Rc;
use webkit2gtk::{SettingsExt as _, *};

const START: &str = "timbre://app/index.html";

/// What `rust/ui` expects of the app around it. `tell` has to answer at once, so the page waits for it.
const BRIDGE: &str = "globalThis.TimbreCore = {
    tell(name, about) {
        const line = new XMLHttpRequest();
        line.open('POST', '/tell/' + name, false);
        line.send(about);
        return line.responseText;
    },
    ask(number, name, about) {
        fetch('/ask/' + name, { method: 'POST', body: about }).then(answer => answer.text())
            .catch(() => '!Timbre did not answer.').then(text => timbreAnswer(number, text));
    },
};";

/// Where YouTube Music keeps its pictures
const PICTURES: &str = "https://i.ytimg.com https://lh3.googleusercontent.com https://yt3.ggpht.com https://yt3.googleusercontent.com";

fn rules() -> String {
    format!("<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; font-src 'self'; connect-src 'self'; img-src 'self' {PICTURES} data:; base-uri 'none'; form-action 'none'\">")
}

pub fn web(bridge: &Rc<Bridge>, screens: PathBuf) -> WebView {
    // Everything that is remembered is in the core, so the page leaves nothing on the disk
    let context = WebContext::new_ephemeral();
    context.set_cache_model(CacheModel::DocumentViewer);
    if let Some(security) = context.security_manager() {
        security.register_uri_scheme_as_secure("timbre");
        security.register_uri_scheme_as_cors_enabled("timbre");
    }
    let host = bridge.clone();
    context.register_uri_scheme("timbre", move |request| answer(&host, &screens, request));

    let manager = UserContentManager::new();
    manager.add_script(&UserScript::new(BRIDGE, UserContentInjectedFrames::TopFrame, UserScriptInjectionTime::Start, &[], &[]));
    let web = WebView::builder().web_context(&context).user_content_manager(&manager).build();
    web.set_background_color(&gdk::RGBA::new(0x1e as f64 / 255.0, 0x1e as f64 / 255.0, 0x1e as f64 / 255.0, 1.0));
    if let Some(settings) = WebViewExt::settings(&web) {
        // Half the memory, and the lists scroll as smoothly as before
        settings.set_hardware_acceleration_policy(HardwareAccelerationPolicy::Never);
        settings.set_enable_back_forward_navigation_gestures(false);
        settings.set_enable_page_cache(false);
        settings.set_enable_webaudio(false);
        settings.set_enable_webgl(false);
        settings.set_enable_media(false);
    }
    web.connect_decide_policy(|_, decision, kind| {
        if kind == PolicyDecisionType::Response {
            return false;
        }
        let to = decision.downcast_ref::<NavigationPolicyDecision>().and_then(|decision| decision.navigation_action()).and_then(|action| action.request()).and_then(|request| request.uri());
        let fine = kind == PolicyDecisionType::NavigationAction && to.is_some_and(|to| to == START);
        if !fine {
            decision.ignore();
        }
        !fine
    });
    // The web view's own menu offers to reload the page and the like. Text fields keep theirs.
    web.connect_context_menu(|_, _, _, place| !place.context_is_editable());
    web.connect_permission_request(|_, request| {
        request.deny();
        true
    });
    // The music goes on in the core while the page starts again
    web.connect_web_process_terminated(|web, _| web.load_uri(START));
    web.load_uri(START);
    web
}

fn answer(bridge: &Rc<Bridge>, screens: &std::path::Path, request: &URISchemeRequest) {
    let path = request.path().unwrap_or_default();
    let says = |answer: Result<serde_json::Value, String>| match answer {
        Ok(value) => format!("={value}"),
        Err(why) => format!("!{why}"),
    };
    if let Some(name) = path.strip_prefix("/tell/") {
        return finish(request, says(bridge.tell(name, &body(request))).into_bytes(), "text/plain;charset=utf-8");
    }
    if let Some(name) = path.strip_prefix("/ask/") {
        let (bridge, name, about, request) = (bridge.clone(), name.to_string(), body(request), request.clone());
        glib::spawn_future_local(async move { finish(&request, says(bridge.ask(&name, about).await).into_bytes(), "text/plain;charset=utf-8") });
        return;
    }
    if let Some(id) = path.strip_prefix(COVERS) {
        let id = glib::Uri::unescape_string(id, None).unwrap_or_default().to_string();
        let (song, folder, request) = (bridge.core.place(&id), bridge.places.scratch.join("covers"), request.clone());
        glib::spawn_future_local(async move {
            let found = gio::spawn_blocking(move || std::fs::read(covers::cover(&id, &song?, &folder)?).ok()).await;
            match found.ok().flatten() {
                Some(bytes) => finish(&request, bytes, "image/jpeg"),
                None => missing(&request),
            }
        });
        return;
    }
    let kind = match path.rsplit('.').next() {
        Some("js") => "text/javascript",
        Some("wasm") => "application/wasm",
        Some("css") => "text/css",
        Some("woff2") => "font/woff2",
        Some("html") => "text/html",
        _ => return missing(request),
    };
    // Nothing above the folder of the screens
    let inside = !path.split('/').any(|part| part == "..");
    match std::fs::read(screens.join(path.trim_start_matches('/'))) {
        Ok(bytes) if inside && kind == "text/html" => finish(request, String::from_utf8_lossy(&bytes).replacen("<head>", &format!("<head>{}", rules()), 1).into_bytes(), kind),
        Ok(bytes) if inside => finish(request, bytes, kind),
        _ => missing(request),
    }
}

fn body(request: &URISchemeRequest) -> String {
    let Some(stream) = request.http_body() else { return "null".into() };
    let mut all = Vec::new();
    while let Ok(piece) = stream.read_bytes(1 << 16, gio::Cancellable::NONE) {
        if piece.is_empty() {
            break;
        }
        all.extend_from_slice(&piece);
    }
    String::from_utf8_lossy(&all).into_owned()
}

fn finish(request: &URISchemeRequest, bytes: Vec<u8>, kind: &str) {
    let length = bytes.len() as i64;
    request.finish(&gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(bytes)), length, Some(kind));
}

fn missing(request: &URISchemeRequest) {
    request.finish_error(&mut glib::Error::new(gio::IOErrorEnum::NotFound, "There is no such page."));
}
