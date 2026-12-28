//! Timbre for Linux: a window with the screens of `rust/ui`, and what they ask of `rust/core`.

mod bridge;
mod care;
mod choose;
mod covers;
mod desktop;
mod discord;
mod duplicates;
mod ffmpeg;
mod folders;
mod lookup;
mod matching;
mod movein;
mod pages;
mod place;
mod sources;
mod tags;
mod tasks;
mod tray;
mod updates;

use bridge::Bridge;
use gtk::{gdk, glib, prelude::*};
use place::Places;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use timbre_core::Core;

fn main() -> glib::ExitCode {
    glib::set_prgname(Some(place::ID));
    glib::set_application_name(place::NAME);
    // Started a second time, it only shows the window of the first
    let app = gtk::Application::new(Some(place::ID), Default::default());
    let window: Rc<RefCell<Option<gtk::ApplicationWindow>>> = Rc::default();
    app.connect_activate(move |app| {
        if let Some(window) = &*window.borrow() {
            return window.present();
        }
        match start(app) {
            Ok(new) => drop(window.replace(Some(new))),
            Err(why) => {
                let text = gtk::MessageDialog::new(gtk::Window::NONE, gtk::DialogFlags::MODAL, gtk::MessageType::Error, gtk::ButtonsType::Close, "Timbre could not start");
                text.set_secondary_text(Some(&why));
                text.run();
                app.quit();
            }
        }
    });
    app.run()
}

fn start(app: &gtk::Application) -> Result<gtk::ApplicationWindow, String> {
    let places = Places::find(|name| std::env::var_os(name).map(Into::into))?;
    std::fs::create_dir_all(&places.scratch).map_err(|why| format!("{}: {why}", places.scratch.display()))?;
    let screens = place::screens(&std::env::current_exe().map_err(|why| why.to_string())?);
    if !screens.join("index.html").exists() {
        return Err(format!("Its screens are missing: {}", screens.display()));
    }
    let core = Arc::new(Core::start(&places.library, &places.scratch)?);
    let moved = movein::move_in(&core, &places.before, &places.library, &places.scratch);
    core.run();
    let bridge = Rc::new(Bridge::new(app, core, places));
    match moved {
        Some(Ok(_)) => bridge.say("Your library is here. The old app still has its own."),
        Some(Err(why)) => bridge.say(why),
        None => {}
    }

    let window = gtk::ApplicationWindow::new(app);
    window.set_title(place::NAME);
    window.set_default_size(1320, 860);
    window.set_geometry_hints(gtk::Widget::NONE, Some(&gdk::Geometry::new(480, 520, 0, 0, 0, 0, 0, 0, 0.0, 0.0, gdk::Gravity::NorthWest)), gdk::WindowHints::MIN_SIZE);
    let web = pages::web(&bridge, screens);
    window.add(&web);
    // Closing the window leaves the music on. The app ends with Quit in its menu.
    let closing = bridge.clone();
    window.connect_delete_event(move |window, _| {
        window.hide();
        closing.core.save();
        glib::Propagation::Stop
    });
    let (shown, ending) = (window.clone(), bridge.clone());
    let actions = desktop::Actions { core: bridge.core.clone(), show: Rc::new(move || shown.present()), quit: Rc::new(move || ending.quit()) };
    desktop::follow(actions.clone(), bridge.places.scratch.join("covers"));
    tray::show(actions);
    window.show_all();
    Ok(window)
}
