//! The icon in the panel, for desktops that show such icons (StatusNotifierItem). Without one, the
//! window comes back from the list of apps.

use crate::desktop::Actions;
use crate::place::{ID, NAME};
use gtk::{gdk_pixbuf, gio, glib, prelude::*};
use std::collections::HashMap;

const ITEM: &str = "/StatusNotifierItem";
const MENU: &str = "/MenuBar";
const ABOUT: &str = r#"<node>
<interface name="org.kde.StatusNotifierItem">
  <method name="Activate"><arg name="x" type="i" direction="in"/><arg name="y" type="i" direction="in"/></method>
  <method name="SecondaryActivate"><arg name="x" type="i" direction="in"/><arg name="y" type="i" direction="in"/></method>
  <method name="ContextMenu"><arg name="x" type="i" direction="in"/><arg name="y" type="i" direction="in"/></method>
  <method name="Scroll"><arg name="delta" type="i" direction="in"/><arg name="orientation" type="s" direction="in"/></method>
  <property name="Category" type="s" access="read"/><property name="Id" type="s" access="read"/><property name="Title" type="s" access="read"/><property name="Status" type="s" access="read"/>
  <property name="WindowId" type="i" access="read"/><property name="IconName" type="s" access="read"/><property name="IconPixmap" type="a(iiay)" access="read"/>
  <property name="ToolTip" type="(sa(iiay)ss)" access="read"/><property name="ItemIsMenu" type="b" access="read"/><property name="Menu" type="o" access="read"/>
</interface>
<interface name="com.canonical.dbusmenu">
  <method name="GetLayout"><arg name="parentId" type="i" direction="in"/><arg name="recursionDepth" type="i" direction="in"/><arg name="propertyNames" type="as" direction="in"/><arg name="revision" type="u" direction="out"/><arg name="layout" type="(ia{sv}av)" direction="out"/></method>
  <method name="GetGroupProperties"><arg name="ids" type="ai" direction="in"/><arg name="propertyNames" type="as" direction="in"/><arg name="properties" type="a(ia{sv})" direction="out"/></method>
  <method name="GetProperty"><arg name="id" type="i" direction="in"/><arg name="name" type="s" direction="in"/><arg name="value" type="v" direction="out"/></method>
  <method name="Event"><arg name="id" type="i" direction="in"/><arg name="eventId" type="s" direction="in"/><arg name="data" type="v" direction="in"/><arg name="timestamp" type="u" direction="in"/></method>
  <method name="EventGroup"><arg name="events" type="a(isvu)" direction="in"/><arg name="idErrors" type="ai" direction="out"/></method>
  <method name="AboutToShow"><arg name="id" type="i" direction="in"/><arg name="needUpdate" type="b" direction="out"/></method>
  <method name="AboutToShowGroup"><arg name="ids" type="ai" direction="in"/><arg name="updatesNeeded" type="ai" direction="out"/><arg name="idErrors" type="ai" direction="out"/></method>
  <signal name="ItemsPropertiesUpdated"><arg type="a(ia{sv})"/><arg type="a(ias)"/></signal><signal name="LayoutUpdated"><arg type="u"/><arg type="i"/></signal>
  <property name="Version" type="u" access="read"/><property name="TextDirection" type="s" access="read"/><property name="Status" type="s" access="read"/><property name="IconThemePath" type="as" access="read"/>
</interface></node>"#;

/// Those without a name are lines between the others. The first has number 1.
const ENTRIES: [&str; 7] = ["Open Timbre", "", "Play / Pause", "Next track", "Previous track", "", "Quit Timbre"];

fn act(actions: &Actions, entry: i32) {
    match entry {
        1 => (actions.show)(),
        3 => actions.core.player.toggle(),
        4 => actions.core.player.next(),
        5 => actions.core.player.previous(),
        7 => (actions.quit)(),
        _ => {}
    }
}

type About = HashMap<String, glib::Variant>;

fn about(entry: i32) -> About {
    match ENTRIES.get((entry - 1).max(0) as usize).filter(|_| entry > 0) {
        Some(&"") => [("type".to_string(), "separator".to_variant())].into(),
        Some(name) => [("label".to_string(), name.to_variant())].into(),
        None => [("children-display".to_string(), "submenu".to_variant())].into(),
    }
}

fn layout(parent: i32) -> glib::Variant {
    let children: Vec<glib::Variant> = if parent == 0 { (1..=ENTRIES.len() as i32).map(|entry| (entry, about(entry), Vec::<glib::Variant>::new()).to_variant()).collect() } else { Vec::new() };
    (1u32, (parent, about(parent), children)).to_variant()
}

fn menu_call(actions: &Actions, method: &str, given: &glib::Variant) -> Option<glib::Variant> {
    Some(match method {
        "GetLayout" => layout(given.get::<(i32, i32, Vec<String>)>()?.0),
        "GetGroupProperties" => {
            let (ids, _) = given.get::<(Vec<i32>, Vec<String>)>()?;
            let ids = if ids.is_empty() { (0..=ENTRIES.len() as i32).collect() } else { ids };
            (ids.into_iter().map(|entry| (entry, about(entry))).collect::<Vec<_>>(),).to_variant()
        }
        "GetProperty" => {
            let (entry, name) = given.get::<(i32, String)>()?;
            (about(entry).remove(&name)?,).to_variant()
        }
        "Event" => {
            let (entry, event, _, _) = given.get::<(i32, String, glib::Variant, u32)>()?;
            if event == "clicked" {
                act(actions, entry);
            }
            return None;
        }
        "EventGroup" => {
            for (entry, event, _, _) in given.get::<(Vec<(i32, String, glib::Variant, u32)>,)>()?.0 {
                if event == "clicked" {
                    act(actions, entry);
                }
            }
            (Vec::<i32>::new(),).to_variant()
        }
        "AboutToShow" => (false,).to_variant(),
        "AboutToShowGroup" => (Vec::<i32>::new(), Vec::<i32>::new()).to_variant(),
        _ => return None,
    })
}

/// Width, height, and the colours of each point: see-through, red, green, blue
type Picture = (i32, i32, Vec<u8>);

fn icon() -> Option<Picture> {
    let loader = gdk_pixbuf::PixbufLoader::new();
    loader.write(include_bytes!("../../../assets/icon.png")).ok()?;
    loader.close().ok()?;
    let picture = loader.pixbuf()?.scale_simple(48, 48, gdk_pixbuf::InterpType::Bilinear)?.add_alpha(false, 0, 0, 0).ok()?;
    let (row, bytes) = (picture.rowstride() as usize, picture.read_pixel_bytes());
    let points = (0..48).flat_map(|y| bytes[y * row..y * row + 48 * 4].chunks_exact(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect::<Vec<_>>()).collect();
    Some((48, 48, points))
}

fn item_property(name: &str, icon: &[Picture]) -> glib::Variant {
    match name {
        "Category" => "ApplicationStatus".to_variant(),
        "Id" => ID.to_variant(),
        "Title" => NAME.to_variant(),
        "Status" => "Active".to_variant(),
        "WindowId" => 0i32.to_variant(),
        // The picture below is used when there is no such icon
        "IconName" => "".to_variant(),
        "IconPixmap" => icon.to_variant(),
        "ToolTip" => ("", Vec::<Picture>::new(), NAME, "Music keeps playing when the window is closed").to_variant(),
        "Menu" => glib::variant::ObjectPath::try_from(MENU.to_string()).expect("it is a path").to_variant(),
        _ => false.to_variant(),
    }
}

pub fn show(actions: Actions) {
    let description = gio::DBusNodeInfo::for_xml(ABOUT).expect("the description is right");
    let interface = move |name: &str| description.lookup_interface(name).expect("it is described above");
    let icon: Vec<Picture> = icon().into_iter().collect();
    gio::bus_get(gio::BusType::Session, gio::Cancellable::NONE, move |bus| {
        let Ok(bus) = bus else { return };
        let clicks = actions.clone();
        let item = bus.register_object(ITEM, &interface("org.kde.StatusNotifierItem"))
            .method_call(move |_, _, _, _, method, _, call| {
                match method {
                    "Activate" => (clicks.show)(),
                    "SecondaryActivate" => clicks.core.player.toggle(),
                    _ => {}
                }
                call.return_value(None);
            })
            .property(move |_, _, _, _, name| item_property(name, &icon)).build();
        let menu = bus.register_object(MENU, &interface("com.canonical.dbusmenu"))
            .method_call(move |_, _, _, _, method, given, call| call.return_value(menu_call(&actions, method, &given).as_ref()))
            .property(|_, _, _, _, name| match name {
                "Version" => 3u32.to_variant(),
                "TextDirection" => "ltr".to_variant(),
                "IconThemePath" => Vec::<String>::new().to_variant(),
                _ => "normal".to_variant(),
            }).build();
        if let Err(why) = item.and(menu) {
            return eprintln!("The icon in the panel is not available: {why}");
        }
        // The panel can start later, or start again
        gio::bus_watch_name_on_connection(&bus, "org.kde.StatusNotifierWatcher", gio::BusNameWatcherFlags::NONE, |bus, _, _| {
            let own = bus.unique_name().unwrap_or_default();
            bus.call(Some("org.kde.StatusNotifierWatcher"), "/StatusNotifierWatcher", "org.kde.StatusNotifierWatcher", "RegisterStatusNotifierItem", Some(&(own.as_str(),).to_variant()), None, gio::DBusCallFlags::NONE, 5000, gio::Cancellable::NONE, |_| {});
        }, |_, _| {});
    });
}
