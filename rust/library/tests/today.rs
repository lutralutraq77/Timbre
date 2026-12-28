//! `today/` was saved by today's interface with made-up music, and given Android's two other files.

use serde_json::{json, Value};
use std::{fs, path::Path, path::PathBuf};
use timbre_library::{open, Kind, Repeat};

fn folder(name: &str, library: &Value) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("timbre-library-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("library.json"), library.to_string()).unwrap();
    folder
}

#[test]
fn opens_what_todays_app_saved_without_losing_anything() {
    let today = open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/today")).unwrap();
    assert_eq!((today.unreadable(), &today.differences), (0, &Vec::new()));
    let saved = &today.saved;
    assert_eq!((saved.library.songs.len(), saved.favourites.songs.len(), saved.playlists.len(), saved.queue.songs.len()), (32, 3, 3, 6));
    assert_eq!((saved.settings.volume, saved.settings.repeat, saved.choices.cache_mb), (0.7, Repeat::Off, 512.0));
    assert_eq!((saved.choices.positions["t13"], saved.choices.play_counts["t1"]), (1500.0, 14.0));
    let download = saved.library.songs.last().unwrap();
    assert_eq!((download.title.as_str(), download.kind, download.downloaded, download.source_id.as_str()), ("Slow Orbit", Kind::Local, true, "online0"));
    assert_eq!(saved.library.songs[0].year, 2025.0, "saved as text");
    assert_eq!(download.other["albumId"], "L-Shallow Water");
    assert_eq!(today.downloads["online0"], *download);
    assert_eq!(today.without_file(), 0);
    assert_eq!(today.path(&saved.library.songs[0].id), None, "Android looks after this one");
    assert!(today.path(&download.id).unwrap().ends_with(format!("audio/{}.m4a", download.id)));
}

#[test]
fn one_strange_entry_costs_no_other_and_stays_in_its_place() {
    let list = json!([{"id": "aaaaaaaaaaa", "title": "One"}, {"id": 7, "title": "Strange"}, {"id": "ccccccccccc", "title": "Two", "year": null, "duration": 3.0}]);
    let today = open(&folder("strange", &json!({"library": list, "playlists": [{"id": "p", "name": "Mix", "tracks": list, "colour": "blue"}]}))).unwrap();
    assert_eq!(today.saved.library.songs.iter().map(|song| song.title.as_str()).collect::<Vec<_>>(), ["One", "Two"]);
    assert_eq!(today.saved.playlists[0].other["colour"], "blue");
    assert_eq!(serde_json::to_value(&today.saved).unwrap()["library"][1], json!({"id": 7, "title": "Strange"}));
    assert_eq!(today.differences, Vec::<String>::new());
    assert!(today.to_string().ends_with("could not be read: 2, would change: 0"), "{today}");
    assert_eq!(today.problems(), ["not read: id: number, title: text"; 2], "says what is wrong, not whose song it is");
}

#[test]
fn notes_what_it_would_change() {
    let today = open(&folder("changed", &json!({"library": [], "index": null}))).err();
    assert!(today.unwrap().starts_with("library.json: "), "a wrong kind of value is an error, not a silent change");
    let today = open(&folder("theme", &json!({"library": [], "timbre": {"cssLive": null, "theme": "Paper"}}))).unwrap();
    assert_eq!((today.differences.len(), today.saved.choices.theme.as_str()), (0, "Paper"));
}

#[test]
fn a_copy_set_aside_during_an_interrupted_save_counts() {
    let folder = folder("aside", &json!({"library": []}));
    fs::write(folder.join("library.json"), "{\"library\": [").unwrap();
    assert!(open(&folder).is_err());
    fs::write(folder.join("library.json.bak"), json!({"library": [{"id": "aaaaaaaaaaa"}]}).to_string()).unwrap();
    assert_eq!(open(&folder).unwrap().saved.library.songs.len(), 1);
}

#[test]
fn never_writes_in_the_folder() {
    let folder = folder("untouched", &json!({"library": []}));
    open(&folder).unwrap();
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
}

#[test]
fn a_song_with_a_strange_detail_is_still_shown_and_the_loss_is_noted() {
    let list = json!([{"id": "local:1", "kind": "local", "title": "One", "trackNumber": "3/12", "book": null, "downloaded": 1, "bitrate": {}}, {"id": "aaaaaaaaaaa", "kind": "other", "title": 1999}]);
    let today = open(&folder("details", &json!({"library": list, "timbre": {"positions": {"a": null, "b": 4}, "playCounts": null}}))).unwrap();
    let songs = &today.saved.library.songs;
    assert_eq!((songs.len(), today.unreadable()), (2, 0));
    assert_eq!((songs[0].track_number, songs[0].book, songs[0].downloaded, songs[0].kind), (3.0, false, true, Kind::Local));
    assert_eq!((songs[1].title.as_str(), songs[1].kind), ("1999", Kind::Youtube));
    assert_eq!(today.saved.choices.positions["b"], 4.0);
    assert!(today.problems().iter().any(|line| line.ends_with("trackNumber")), "{:?}", today.problems());
}
