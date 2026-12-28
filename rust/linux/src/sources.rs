//! Music on the Internet Archive and on SoundCloud. A song on SoundCloud is only saved when the artist
//! offers it for download.

use crate::care::free_name;
use crate::folders::Folders;
use crate::lookup::{encode, number, text, AGENT};
use crate::movein::COVERS;
use crate::tags::{self, beside, Temporary};
use crate::tasks::{Working, CANCELLED};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use timbre_core::Core;
use timbre_files::Tags;

const ARCHIVE: &str = "https://archive.org";
/// Best first
const RANK: [&str; 6] = ["flac", "wav", "m4a", "ogg", "opus", "mp3"];

fn archive(core: &Core, address: &str) -> Result<Value, String> {
    let answer = core.fetch(address, AGENT).ok_or("Cannot reach the Internet Archive.")?;
    if !(200..300).contains(&answer.status) {
        return Err("The Internet Archive is not answering. Try again in a moment.".into());
    }
    serde_json::from_slice(&answer.bytes).map_err(|_| "The Internet Archive returned an unreadable answer.".into())
}

fn is_item(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|letter| letter.is_ascii_alphanumeric() || b"_.-".contains(&letter))
}

/// The first year in a text, such as "Recorded 1977-05-08"
fn year(value: &Value) -> u32 {
    let text = text(value, 300);
    text.split(|letter: char| !letter.is_ascii_digit()).filter(|part| part.len() == 4).find_map(|part| part.parse().ok().filter(|year| (1800..2100).contains(year))).unwrap_or(0)
}

/// "4:05", "1:02:03" or "245.3"
fn seconds(value: &Value) -> f64 {
    let parts: Option<Vec<f64>> = text(value, 50).split(':').map(|part| part.parse().ok()).collect();
    parts.map_or(0.0, |parts| parts.into_iter().fold(0.0, |sum, part| sum * 60.0 + part).round())
}

fn ending(name: &str) -> String {
    name.rsplit_once('.').map(|(_, ending)| ending.to_lowercase()).unwrap_or_default()
}

/// The kind of sound in a file of the Archive. Apple Lossless can't be told from the others by its name.
fn kind(entry: &Value) -> Option<&'static str> {
    let (name, label) = (entry["name"].as_str()?, entry["format"].as_str().unwrap_or("").to_lowercase());
    let by_label = match label.as_str() {
        "flac" | "24bit flac" => "flac",
        "wave" => "wav",
        "ogg vorbis" => "ogg",
        "opus" => "opus",
        "aac" => "m4a",
        "apple lossless audio" => return None,
        label if label.ends_with("mp3") => "mp3",
        _ => "",
    };
    let ending = ending(name);
    let kind = if by_label.is_empty() { ending.as_str() } else { by_label };
    RANK.into_iter().find(|known| *known == kind && ending == kind)
}

/// The songs in an item. Of each song only the best file is listed.
fn songs_in(id: &str, data: &Value) -> Result<Value, String> {
    let about = &data["metadata"];
    let rank = |song: &Value| (RANK.iter().position(|kind| song["extension"] == *kind), std::cmp::Reverse(song["size"].as_u64()));
    let mut best: HashMap<String, Value> = HashMap::new();
    for entry in data["files"].as_array().into_iter().flatten() {
        let Some(kind) = kind(entry) else { continue };
        let name = entry["name"].as_str().unwrap_or_default();
        if text(&entry["private"], 10) == "true" || name.split('/').any(|part| part == "..") {
            continue;
        }
        let or = |one: &Value, others: &[&Value]| [&[one], others].concat().into_iter().map(|value| text(value, 300)).find(|text| !text.is_empty()).unwrap_or_default();
        let stem = Path::new(name).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        // "3/12" is the third
        let track = text(&entry["track"], 20).split(|letter: char| !letter.is_ascii_digit()).next().and_then(|track| track.parse::<u32>().ok()).unwrap_or(0);
        let song = json!({ "name": name, "extension": kind, "size": text(&entry["size"], 20).parse::<u64>().unwrap_or(0), "title": or(&entry["title"], &[&stem.into()]),
            "artist": or(&entry["artist"], &[&entry["creator"], &about["creator"]]), "track": track, "duration": seconds(&entry["length"]) });
        let original = if entry["source"] == "derivative" { entry["original"].as_str() } else { None }.unwrap_or(name).to_string();
        match best.get(&original) {
            Some(other) if rank(other) <= rank(&song) => {}
            _ => drop(best.insert(original, song)),
        }
    }
    if best.is_empty() {
        return Err("This item has no songs Timbre can play.".into());
    }
    let mut songs: Vec<Value> = best.into_values().collect();
    songs.sort_by_cached_key(|song| natural(song["name"].as_str().unwrap_or_default()));
    let title = Some(text(&about["title"], 300)).filter(|title| !title.is_empty()).unwrap_or(id.into());
    Ok(json!({ "id": id, "title": title, "artist": text(&about["creator"], 300), "year": Some(year(&about["date"])).filter(|year| *year > 0).unwrap_or(year(&about["year"])), "songs": songs }))
}

/// So that "10" comes after "9"
fn natural(name: &str) -> Vec<(u64, String)> {
    let mut parts = vec![(0u64, String::new())];
    let mut in_number = false;
    for letter in name.to_lowercase().chars() {
        let digit = letter.to_digit(10);
        if digit.is_some() && !in_number {
            parts.push((0, String::new()));
        }
        in_number = digit.is_some();
        let last = parts.last_mut().unwrap();
        match digit {
            Some(digit) => last.0 = last.0.saturating_mul(10).saturating_add(digit.into()),
            None => last.1.push(letter),
        }
    }
    parts
}

pub fn songs(core: &Core, id: &str) -> Result<Value, String> {
    if !is_item(id) {
        return Err("That is not an Internet Archive item.".into());
    }
    songs_in(id, &archive(core, &format!("{ARCHIVE}/metadata/{id}"))?)
}

pub fn search(core: &Core, provider: &str, query: &str) -> Result<Value, String> {
    let query = text(&query.into(), 200);
    match provider {
        _ if query.is_empty() => Err("Enter something to search for.".into()),
        "soundcloud" => {
            let found = soundcloud(core, &format!("/search/tracks?limit=15&q={}", encode(&query)))?;
            Ok(found["collection"].as_array().into_iter().flatten().filter_map(from_soundcloud).collect())
        }
        "archive" => {
            // Words such as "title:" would be read as commands
            let words: String = query.chars().flat_map(|letter| if "+-&|!(){}[]^\"~*?:\\/".contains(letter) { vec!['\\', letter] } else { vec![letter] }).collect();
            let found = archive(core, &format!("{ARCHIVE}/advancedsearch.php?rows=25&page=1&output=json&fl%5B%5D=identifier&fl%5B%5D=title&fl%5B%5D=creator&fl%5B%5D=year&q={}", encode(&format!("{words} AND mediatype:(audio)"))))?;
            Ok(items_in(&found))
        }
        _ => Err("Choose where to search.".into()),
    }
}

fn items_in(found: &Value) -> Value {
    found["response"]["docs"].as_array().into_iter().flatten().filter_map(|item| {
        let id = item["identifier"].as_str().filter(|id| is_item(id))?;
        let title = Some(text(&item["title"], 300)).filter(|title| !title.is_empty()).unwrap_or(id.into());
        Some(json!({ "id": id, "title": title, "artist": text(&item["creator"], 300), "year": year(&item["year"]), "album": true }))
    }).collect()
}

fn from_soundcloud(item: &Value) -> Option<Value> {
    Some(json!({ "id": item["id"].as_u64()?.to_string(), "title": Some(text(&item["title"], 300)).filter(|title| !title.is_empty()).unwrap_or("Untitled".into()),
        "artist": text(&item["user"]["username"], 300), "duration": (item["duration"].as_f64().unwrap_or(0.0) / 1000.0).round() }))
}

/// The key that SoundCloud's own page uses. It is in one of the last scripts there.
fn key_in(script: &str) -> Option<String> {
    let (_, rest) = script.split_once("client_id:\"").or_else(|| script.split_once("client_id=")).or_else(|| script.split_once("\"client_id\":\""))?;
    let key: String = rest.chars().take_while(char::is_ascii_alphanumeric).collect();
    (key.len() == 32).then_some(key)
}

fn scripts_in(page: &str) -> Vec<&str> {
    page.split("<script").skip(1).filter_map(|part| part.split_once('>')?.0.split_once("src=\"")?.1.split('"').next()).filter(|address| address.starts_with("https://")).collect()
}

fn soundcloud(core: &Core, path: &str) -> Result<Value, String> {
    const LOST: &str = "Cannot reach SoundCloud. Try again in a moment.";
    static KEY: Mutex<Option<String>> = Mutex::new(None);
    let mut key = KEY.lock().unwrap_or_else(|broken| broken.into_inner());
    let get = |address: &str| core.fetch(address, "Mozilla/5.0").ok_or(LOST);
    // A key that was good before can have ended
    for _ in 0..2 {
        if key.is_none() {
            let page = String::from_utf8_lossy(&get("https://soundcloud.com/")?.bytes).into_owned();
            *key = scripts_in(&page).into_iter().rev().find_map(|script| key_in(&String::from_utf8_lossy(&get(script).ok()?.bytes)));
        }
        let Some(known) = &*key else { return Err(LOST.into()) };
        let answer = get(&format!("https://api-v2.soundcloud.com{path}{}client_id={known}", if path.contains('?') { '&' } else { '?' }))?;
        match answer.status {
            200..=299 => return serde_json::from_slice(&answer.bytes).map_err(|_| LOST.into()),
            401 | 403 => *key = None,
            404 => return Err("This song is private or no longer on SoundCloud.".into()),
            _ => return Err(LOST.into()),
        }
    }
    Err(LOST.into())
}

/// A file to fetch, and what to call it
struct Wanted {
    address: String,
    /// Not known for SoundCloud until it is there
    ending: Option<String>,
    track: u32,
    tags: Tags,
}

/// What kind of sound a file has, if Timbre plays it
fn look(file: &Path) -> Option<&'static str> {
    let mut start = Vec::new();
    File::open(file).ok()?.take(36).read_to_end(&mut start).ok()?;
    match &start[..] {
        [b'f', b'L', b'a', b'C', ..] => Some("flac"),
        [b'R', b'I', b'F', b'F', ..] => Some("wav"),
        [b'O', b'g', b'g', b'S', ..] => Some(if start.ends_with(b"OpusHead") { "opus" } else { "ogg" }),
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => Some("m4a"),
        [b'I', b'D', b'3', ..] | [0xff, 0xe0..=0xff, ..] => Some("mp3"),
        _ => None,
    }
}

/// Looked up again here, so that the screens can never choose an address
fn wanted(core: &Core, provider: &str, id: &str, names: &[String]) -> Result<(String, Vec<Wanted>), String> {
    if provider == "archive" {
        let item = songs(core, id)?;
        let (title, artist) = (text(&item["title"], 300), text(&item["artist"], 300));
        let all: Vec<Wanted> = item["songs"].as_array().into_iter().flatten().filter(|song| names.iter().any(|name| song["name"] == **name)).map(|song| {
            let path: Vec<String> = song["name"].as_str().unwrap_or_default().split('/').map(encode).collect();
            let track = number(&song["track"], 999);
            Wanted { address: format!("{ARCHIVE}/download/{id}/{}", path.join("/")), ending: song["extension"].as_str().map(String::from), track,
                tags: Tags { title: text(&song["title"], 300), artist: text(&song["artist"], 300), album: title.clone(), year: number(&item["year"], 9999), track, ..Tags::default() } }
        }).collect();
        if all.is_empty() {
            return Err("Choose at least one song.".into());
        }
        return Ok((if artist.is_empty() { title } else { format!("{artist} - {title}") }, all));
    }
    if provider != "soundcloud" || id.is_empty() || !id.bytes().all(|letter| letter.is_ascii_digit()) {
        return Err("That is not a SoundCloud song.".into());
    }
    let about = soundcloud(core, &format!("/tracks/{id}"))?;
    let offered = about["downloadable"] == true && about["has_downloads_left"] != false;
    let address = if offered { soundcloud(core, &format!("/tracks/{id}/download")).ok() } else { None };
    let address = address.and_then(|answer| Some(answer["redirectUri"].as_str().filter(|address| address.starts_with("https://"))?.to_string()));
    let address = address.ok_or("The artist does not offer this song for download. You can listen to it on SoundCloud.")?;
    let song = from_soundcloud(&about).ok_or("This song is private or no longer on SoundCloud.")?;
    Ok((String::new(), vec![Wanted { address, ending: None, track: 0, tags: Tags { title: text(&song["title"], 300), artist: text(&song["artist"], 300), ..Tags::default() } }]))
}

/// Fetches one, adds the tags it lacks and gives its place
fn fetch(core: &Core, wanted: &Wanted, folder: &Path, progress: impl FnMut(u64, Option<u64>) -> bool) -> Result<PathBuf, String> {
    let new = Temporary::new(beside(&folder.join("song"), "part"));
    core.fetch_file(&wanted.address, AGENT, &new.0, progress)?;
    let found = look(&new.0).ok_or("This song is in a format Timbre cannot play.")?;
    let ending = wanted.ending.as_deref().unwrap_or(found);
    let number = if wanted.track > 0 { format!("{:02} ", wanted.track) } else { String::new() };
    let place = free_name(folder, &safe(&format!("{number}{}", wanted.tags.title)), ending);
    fs::rename(&new.0, &place).map_err(|why| format!("Could not save the file: {why}"))?;
    // Tags that are in the file already are the uploader's own, and stay
    if let Ok(info) = File::open(&place).map_err(|why| why.to_string()).and_then(|file| timbre_files::read(file, &format!("a.{ending}"))) {
        if info.title.is_empty() || info.artist.is_empty() || info.album.is_empty() {
            let or = |has: String, ours: &String| if has.is_empty() { ours.clone() } else { has };
            let nr = |has: u32, ours: u32| if has > 0 { has } else { ours };
            let tags = Tags { title: or(info.title, &wanted.tags.title), artist: or(info.artist, &wanted.tags.artist), album: or(info.album, &wanted.tags.album), year: nr(info.year, wanted.tags.year), track: nr(info.track, wanted.tags.track), ..Tags::default() };
            if let Err(why) = tags::save(&place, tags) {
                eprintln!("Could not tag the saved song: {why}");
            }
        }
    }
    Ok(place)
}

fn safe(name: &str) -> String {
    let name: String = name.chars().map(|letter| if letter < ' ' || "/\\:*?\"<>|".contains(letter) { '_' } else { letter }).take(100).collect();
    // Folders count in bytes, and there are up to four in a letter
    let name = &name[..name.floor_char_boundary(200)];
    // A name that begins with a dot is hidden
    let name = name.trim().trim_start_matches('.').to_string();
    if name.is_empty() { "Untitled".into() } else { name }
}

/// Saves songs into a folder of the user, and adds them to the library
pub fn save(core: &Core, folders: &Mutex<Folders>, folder: &Path, provider: &str, id: &str, names: &[String], working: &Working) -> Result<Value, String> {
    let (inside, wanted) = wanted(core, provider, id, names)?;
    let folder = if inside.is_empty() { folder.to_path_buf() } else { folder.join(safe(&inside)) };
    fs::create_dir_all(&folder).map_err(|why| format!("Could not save there: {why}"))?;
    let (mut places, mut problem) = (Vec::new(), None);
    for (at, song) in wanted.iter().enumerate() {
        let progress = |come: u64, all: Option<u64>| working.at(at * 100 + all.map_or(0, |all| (come * 100 / all.max(1)) as usize), wanted.len() * 100);
        match fetch(core, song, &folder, progress) {
            Ok(place) => places.push(place),
            Err(_) if working.cancelled() => break,
            Err(why) => problem = Some(why),
        }
    }
    if places.is_empty() {
        let why = if wanted.len() == 1 { problem.unwrap_or_default() } else { "None of the songs could be downloaded. Try again in a moment.".into() };
        return Err(if working.cancelled() { CANCELLED.into() } else { why });
    }
    let added = core.add_files(&places, false, COVERS, |_| true)?;
    folders.lock().unwrap_or_else(|broken| broken.into_inner()).remember(&places)?;
    let failed = if working.cancelled() { 0 } else { wanted.len() - places.len() };
    Ok(json!({ "saved": added.songs.len(), "failed": failed }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_each_song_in_the_archive_the_best_file_is_listed() {
        let file = |name: &str, format: &str, original: &str| json!({ "name": name, "format": format, "source": if original.is_empty() { "original" } else { "derivative" }, "original": original, "size": "1000", "length": "4:05", "track": "2/9" });
        let data = json!({ "metadata": { "title": "A Concert", "creator": ["Ada", "Bo"], "date": "1977-05-08" }, "files": [
            file("d1/t10.flac", "Flac", ""), file("d1/t10.mp3", "VBR MP3", "d1/t10.flac"), file("d1/t9.flac", "24bit Flac", ""), file("d1/t9.ogg", "Ogg Vorbis", "d1/t9.flac"),
            file("cover.jpg", "JPEG", ""), file("../up.mp3", "VBR MP3", ""), file("lossless.m4a", "Apple Lossless Audio", ""), json!({ "name": "secret.mp3", "format": "VBR MP3", "private": "true" })] });
        let item = songs_in("concert", &data).unwrap();
        let names: Vec<&str> = item["songs"].as_array().unwrap().iter().map(|song| song["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["d1/t9.flac", "d1/t10.flac"]);
        assert_eq!((&item["artist"], &item["year"]), (&json!("Ada, Bo"), &json!(1977)));
        assert_eq!((&item["songs"][0]["title"], &item["songs"][0]["track"], &item["songs"][0]["duration"]), (&json!("t9"), &json!(2), &json!(245.0)));
        assert!(songs_in("none", &json!({ "files": [] })).is_err());
        assert!(!is_item("a/b") && !is_item("") && is_item("gd1977-05-08.sbd"));
    }

    #[test]
    fn search_results_are_read() {
        let found = json!({ "response": { "docs": [{ "identifier": "one", "title": "One", "creator": "Ada", "year": 1999 }, { "identifier": "../bad" }] } });
        assert_eq!(items_in(&found), json!([{ "id": "one", "title": "One", "artist": "Ada", "year": 1999, "album": true }]));
        let track = json!({ "id": 12, "title": "Song", "duration": 61500, "user": { "username": "bo" } });
        assert_eq!(from_soundcloud(&track), Some(json!({ "id": "12", "title": "Song", "artist": "bo", "duration": 62.0 })));
    }

    #[test]
    fn the_key_is_found_in_the_last_scripts() {
        let page = r#"<script>window.a=1</script><script crossorigin src="https://a.example/0-1.js"></script><script src="https://a.example/2.js"></script>"#;
        assert_eq!(scripts_in(page), ["https://a.example/0-1.js", "https://a.example/2.js"]);
        let key = "aB3".repeat(10) + "zz";
        assert_eq!(key_in(&format!("x({{client_id:\"{key}\",y:1}})")), Some(key));
        assert_eq!(key_in("client_id:\"short\""), None);
    }

    #[test]
    fn names_are_safe_in_every_folder() {
        assert_eq!([safe("AC/DC: Live"), safe("..hidden"), safe(" ")], ["AC_DC_ Live", "hidden", "Untitled"]);
        assert_eq!(safe(&"大".repeat(120)), "大".repeat(66));
    }
}
