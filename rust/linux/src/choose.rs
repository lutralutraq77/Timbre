//! The windows of the desktop in which the user chooses files

use gtk::{glib, prelude::*, FileChooserAction, FileChooserNative, FileFilter, ResponseType};
use std::path::{Path, PathBuf};

pub enum What {
    Files,
    Folder,
}

fn window() -> Option<gtk::Window> {
    gtk::gio::Application::default()?.downcast::<gtk::Application>().ok()?.windows().into_iter().next()
}

async fn ask(chooser: FileChooserNative) -> Vec<PathBuf> {
    chooser.set_modal(true);
    let answer = chooser.run_future().await;
    let chosen = if answer == ResponseType::Accept { chooser.filenames() } else { Vec::new() };
    chooser.destroy();
    chosen
}

/// Not every computer has a folder for music and the like
fn folder_for(what: glib::UserDirectory) -> PathBuf {
    glib::user_special_dir(what).filter(|folder| folder.is_dir()).unwrap_or(glib::home_dir())
}

/// Empty if the user changed their mind
pub async fn open(title: &str, button: Option<&str>, what: What) -> Vec<PathBuf> {
    let action = if matches!(what, What::Folder) { FileChooserAction::SelectFolder } else { FileChooserAction::Open };
    let chooser = FileChooserNative::new(Some(title), window().as_ref(), action, button, None);
    if let What::Files = what {
        chooser.set_select_multiple(true);
        let filter = FileFilter::new();
        filter.set_name(Some("Audio"));
        for ending in timbre_files::FORMATS {
            filter.add_pattern(&format!("*.{ending}"));
            filter.add_pattern(&format!("*.{}", ending.to_uppercase()));
        }
        chooser.add_filter(filter);
    }
    chooser.set_current_folder(folder_for(glib::UserDirectory::Music));
    ask(chooser).await
}

/// Where to save a file with this name. The desktop asks before one is replaced.
pub async fn save(title: &str, button: Option<&str>, name: &str, folder: glib::UserDirectory) -> Option<PathBuf> {
    let chooser = FileChooserNative::new(Some(title), window().as_ref(), FileChooserAction::Save, button, None);
    chooser.set_do_overwrite_confirmation(true);
    chooser.set_current_folder(folder_for(folder));
    chooser.set_current_name(name);
    let place = ask(chooser).await.pop()?;
    // Whoever deletes the ending with the old name still wants a file that opens
    let ending = Path::new(name).extension()?;
    Some(if place.extension().is_some() { place } else { place.with_extension(ending) })
}

/// The same from another thread, which waits for the answer
pub fn save_from_afar(title: &'static str, button: &'static str, name: String, folder: glib::UserDirectory) -> Option<PathBuf> {
    let (tell, told) = std::sync::mpsc::channel();
    glib::MainContext::default().invoke(move || {
        glib::spawn_future_local(async move { tell.send(save(title, Some(button), &name, folder).await) });
    });
    told.recv().ok().flatten()
}
