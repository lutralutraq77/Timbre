//! Brings the library of the app before this one along, the first time Timbre starts.
//! That app's own folder is only read, so it goes on working.

use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use timbre_core::Core;

/// Covers have this address there, with the id of the song behind it
const COVERS_BEFORE: &str = "musical://app/cover/";
pub const COVERS: &str = "/cover/";
/// A copy of what was found is kept here, beside the new library
const KEPT: &str = "before-rust-linux";
/// This is there while the library could not be brought over
const FAILED: &str = "not-moved-in";

/// What the user has to know, if there is anything to say. `None` if there was nothing to bring.
pub fn move_in(core: &Core, before: &Path, library: &Path, scratch: &Path) -> Option<Result<String, String>> {
    // Once there is a library here, that one counts. An empty one doesn't, if the last try failed.
    let failed = library.join(FAILED);
    let again = failed.exists() && is_empty(core);
    if library.join("library.json").exists() && !again || !before.join("library.json").exists() {
        return None;
    }
    let done = bring(core, before, library, scratch);
    let _ = if done.is_ok() { fs::remove_file(&failed) } else { fs::write(&failed, "") };
    Some(done.map_err(|why| format!("Your library could not be brought over: {why} It is still where it was.")))
}

fn is_empty(core: &Core) -> bool {
    core.tell("library", "null").is_ok_and(|all| ["library", "favourites", "playlists"].iter().all(|name| all[*name].as_array().is_none_or(Vec::is_empty)))
}

fn bring(core: &Core, before: &Path, library: &Path, scratch: &Path) -> Result<String, String> {
    let said = |e: std::io::Error| format!("{e}.");
    let bytes = fs::read(before.join("library.json")).map_err(said)?;
    let kept = library.join(KEPT);
    fs::create_dir_all(&kept).map_err(said)?;
    fs::write(kept.join("library.json"), &bytes).map_err(said)?;
    for name in ["folders.json", "file-checks.json", "scrobbles.json"] {
        // Not everyone has these, and without them nothing is lost that can't be made again
        let _ = fs::copy(before.join(name), kept.join(name)).and_then(|_| fs::copy(before.join(name), library.join(name)));
    }
    connections(before, library);

    let lists = convert(serde_json::from_slice(&bytes).map_err(|e| format!("{e}."))?)?;
    let stage = scratch.join("moving-in");
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage).map_err(said)?;
    let taken = lists.iter().try_for_each(|(name, list)| fs::write(stage.join(name), list.to_string())).map_err(said).and_then(|()| core.take_over(&stage));
    let _ = fs::remove_dir_all(&stage);
    taken
}

/// One file with everything becomes the three that `timbre-library` reads
fn convert(mut library: Value) -> Result<[(&'static str, Value); 3], String> {
    let all = library.as_object_mut().ok_or("It is no library.")?;
    let files = all.remove("localFiles").filter(Value::is_object).unwrap_or(json!({}));
    // Sound outputs have other names here
    if let Some(choices) = all.get_mut("timbre").and_then(Value::as_object_mut) {
        choices.remove("outputId");
    }
    covers(&mut library);
    let songs = library["library"].as_array().into_iter().flatten();
    let downloads: Map<String, Value> = songs.filter(|song| song["downloaded"] == true)
        .filter_map(|song| Some((song["sourceId"].as_str().filter(|id| !id.is_empty())?.to_string(), song.clone()))).collect();
    Ok([("library.json", library), ("files.json", files), ("downloads.json", downloads.into())])
}

fn covers(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            for (name, value) in fields {
                match value.as_str().and_then(|text| text.strip_prefix(COVERS_BEFORE)) {
                    Some(id) if name == "artwork" => *value = format!("{COVERS}{id}").into(),
                    _ => covers(value),
                }
            }
        }
        Value::Array(all) => all.iter_mut().for_each(covers),
        _ => {}
    }
}

/// Last.fm and Discord. Someone who isn't connected loses nothing, so nothing is said about it.
fn connections(before: &Path, library: &Path) {
    let Some(Value::Object(all)) = fs::read(before.join("connections.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()) else { return };
    let some = |names: &[&str]| -> Value { names.iter().filter_map(|name| Some((name.to_string(), all.get(*name)?.clone()))).collect::<Map<_, _>>().into() };
    let lastfm = some(&["apiKey", "apiSecret", "session", "username"]);
    if lastfm["session"].is_string() {
        let _ = keep_secret(&library.join("lastfm.json"), &lastfm.to_string());
    }
    let _ = keep_secret(&library.join("discord.json"), &some(&["clientId", "discordOn"]).to_string());
}

/// Writes a file that only this user can read
pub fn keep_secret(path: &Path, text: &str) -> std::io::Result<()> {
    let new = path.with_extension("json.new");
    // One that is left from a crash could have been made for everyone
    let _ = fs::remove_file(&new);
    let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(new, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    const SONG: &str = "local:6f1ed002ab5595859014ebf0951522d9";

    fn folders(name: &str) -> [PathBuf; 3] {
        let home = std::env::temp_dir().join(format!("timbre-linux-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        ["before", "library", "scratch"].map(|name| {
            fs::create_dir_all(home.join(name)).unwrap();
            home.join(name)
        })
    }

    /// As version 1.3.0 for Linux writes it
    fn todays() -> Value {
        let own = json!({ "id": SONG, "kind": "local", "title": "Own", "artist": "Ada", "hasArtwork": true, "artwork": format!("musical://app/cover/{}", SONG.replace(':', "%3A")), "duration": 3.5, "added": 1 });
        let saved = json!({ "id": "local:2", "kind": "local", "title": "Saved", "downloaded": true, "sourceId": "dQw4w9WgXcQ", "artwork": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg" });
        let chapter = json!({ "id": "local:3:chapter:0", "kind": "local", "title": "One", "book": true, "startTime": 0, "endTime": 60, "duration": 60 });
        json!({ "library": [own, saved, chapter], "favourites": [own], "queue": [own], "index": 0, "searchHistory": ["ada"],
            "playlists": [{ "id": "p1", "name": "Mine", "tracks": [saved, own] }], "settings": { "autoplay": false, "shuffle": true, "repeat": "all", "volume": 0.4 },
            "timbre": { "theme": "Paper", "navModel": "Top bar", "cssLive": "", "cacheMb": 1024, "outputId": "c0ffee", "discordHideBooks": false, "positions": { "local:3:chapter:0": 12 }, "playCounts": { "dQw4w9WgXcQ": 3 }, "artistMetadata": {} },
            "localFiles": { SONG: "/music/own.mp3", "local:2": "/music/saved.webm", "local:3": "/books/one.m4b", "local:3:chapter:0": "/books/one.m4b" } })
    }

    #[test]
    fn todays_library_comes_along_and_stays_where_it_was() {
        let [before, library, scratch] = folders("comes-along");
        let text = todays().to_string();
        fs::write(before.join("library.json"), &text).unwrap();
        fs::write(before.join("folders.json"), "{\"folders\":[\"/music\"]}").unwrap();
        fs::write(before.join("connections.json"), r#"{"apiKey":"k","apiSecret":"s","session":"t","username":"Ada","clientId":"1234567890123456","discordOn":true}"#).unwrap();
        let core = Core::start(&library, &scratch).unwrap();
        let report = move_in(&core, &before, &library, &scratch).unwrap().unwrap();
        assert!(report.contains("could not be read: 0, would change: 0"), "{report}");

        let whole = core.tell("library", "null").unwrap();
        let cover = format!("/cover/{}", SONG.replace(':', "%3A"));
        for song in [&whole["library"][0], &whole["favourites"][0], &whole["playlists"][0]["tracks"][1]] {
            assert_eq!((&song["title"], &song["artwork"]), (&json!("Own"), &json!(cover)));
        }
        assert_eq!(whole["library"].as_array().unwrap().len(), 3);
        assert_eq!(whole["library"][1]["artwork"], "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg");
        assert_eq!(whole["files"], todays()["localFiles"]);
        assert_eq!((&whole["choices"]["theme"], &whole["choices"]["navModel"], &whole["choices"]["outputId"]), (&json!("Paper"), &json!("Top bar"), &json!("")));
        assert_eq!((&whole["choices"]["positions"]["local:3:chapter:0"], &whole["choices"]["playCounts"]["dQw4w9WgXcQ"]), (&json!(12.0), &json!(3.0)));
        let (_, queue, _) = core.player.queue();
        assert_eq!(queue.iter().map(|song| song.title.as_str()).collect::<Vec<_>>(), ["Own"]);
        let downloads: Value = serde_json::from_slice(&fs::read(library.join("downloads.json")).unwrap()).unwrap();
        assert_eq!(downloads["dQw4w9WgXcQ"]["id"], "local:2");

        // The app before this one finds everything as it left it, and there is a copy
        assert_eq!(fs::read_to_string(before.join("library.json")).unwrap(), text);
        assert_eq!(fs::read_dir(&before).unwrap().count(), 3);
        assert_eq!(fs::read_to_string(library.join(KEPT).join("library.json")).unwrap(), text);
        assert!(library.join("folders.json").exists());
        let secret = library.join("lastfm.json");
        assert_eq!(fs::metadata(&secret).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(serde_json::from_slice::<Value>(&fs::read(secret).unwrap()).unwrap(), json!({ "apiKey": "k", "apiSecret": "s", "session": "t", "username": "Ada" }));
        assert!(!scratch.join("moving-in").exists());
        // Only the first time
        assert!(move_in(&core, &before, &library, &scratch).is_none());
    }

    #[test]
    fn a_library_that_is_broken_is_mentioned_and_left_alone() {
        let [before, library, scratch] = folders("broken");
        fs::write(before.join("library.json"), "{\"library\":[").unwrap();
        let core = Core::start(&library, &scratch).unwrap();
        let why = move_in(&core, &before, &library, &scratch).unwrap().unwrap_err();
        assert!(why.starts_with("Your library could not be brought over"), "{why}");
        assert_eq!(fs::read_to_string(before.join("library.json")).unwrap(), "{\"library\":[");
        assert_eq!(core.tell("library", "null").unwrap()["library"], json!([]));

        // At the next start it is tried again, though there is a library now
        core.save();
        assert!(library.join("library.json").exists());
        fs::write(before.join("library.json"), todays().to_string()).unwrap();
        assert!(move_in(&core, &before, &library, &scratch).unwrap().is_ok());
        assert_eq!(core.tell("library", "null").unwrap()["library"].as_array().unwrap().len(), 3);
        assert!(!library.join(FAILED).exists() && move_in(&core, &before, &library, &scratch).is_none());
    }

    #[test]
    fn someone_new_starts_with_an_empty_library() {
        let [before, library, scratch] = folders("new");
        let core = Core::start(&library, &scratch).unwrap();
        assert!(move_in(&core, &before, &library, &scratch).is_none());
    }
}
