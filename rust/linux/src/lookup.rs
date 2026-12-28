//! Finds what a song is called, at Deezer and MusicBrainz

use crate::matching::{rank, Facts, Record};
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use timbre_core::{Core, Song};

pub const AGENT: &str = concat!("Timbre/", env!("CARGO_PKG_VERSION"));
const DEEZER: &str = "https://api.deezer.com";
const MUSICBRAINZ: &str = "https://musicbrainz.org/ws/2/recording";

/// For an address
pub fn encode(text: &str) -> String {
    text.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

/// Text or a list of it, on one line
pub fn text(value: &Value, most: usize) -> String {
    let text = match value {
        Value::Array(all) => all.iter().filter_map(Value::as_str).filter(|text| !text.is_empty()).collect::<Vec<_>>().join(", "),
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    };
    text.chars().map(|letter| if letter < ' ' { ' ' } else { letter }).collect::<String>().trim().chars().take(most).collect()
}

/// A number, or text with one: 0 if it is none, or too large
pub fn number(value: &Value, most: u32) -> u32 {
    let number = value.as_f64().or_else(|| value.as_str()?.trim().parse().ok()).unwrap_or(0.0);
    if (1.0..=f64::from(most)).contains(&number) { number as u32 } else { 0 }
}

/// "1977-10-14" as 1977
fn year(date: &Value) -> u32 {
    date.as_str().and_then(|date| date.get(..4)?.parse().ok()).unwrap_or(0)
}

fn ask(core: &Core, address: &str, service: &str) -> Result<Value, String> {
    let answer = core.fetch(address, AGENT).ok_or(format!("Cannot reach {service}."))?;
    match answer.status {
        200..=299 => {}
        429 | 503 => return Err(format!("{service} is busy. Try again in a moment.")),
        _ => return Err(format!("{service} returned an error.")),
    }
    let data: Value = serde_json::from_slice(&answer.bytes).map_err(|_| format!("{service} returned an unreadable answer."))?;
    match &data["error"] {
        Value::Null => Ok(data),
        error if error["code"] == 4 => Err(format!("{service} is busy. Try again in a moment.")),
        _ => Err(format!("{service} could not find that.")),
    }
}

fn from_deezer(data: &Value) -> Vec<Record> {
    data["data"].as_array().into_iter().flatten().filter(|item| item["id"].is_number() && item["title"].is_string()).map(|item| Record {
        provider: "deezer", id: item["id"].to_string(), title: text(&item["title"], 500), artist: text(&item["artist"]["name"], 300), album: text(&item["album"]["title"], 500),
        length: item["duration"].as_f64().unwrap_or(0.0), year: 0,
    }).collect()
}

fn from_musicbrainz(data: &Value) -> Vec<Record> {
    data["recordings"].as_array().into_iter().flatten().filter_map(|item| {
        let release = &item["releases"][0];
        let artist: String = item["artist-credit"].as_array().into_iter().flatten().map(|credit| credit["name"].as_str().unwrap_or("").to_string() + credit["joinphrase"].as_str().unwrap_or("")).collect();
        Some(Record { provider: "musicbrainz", id: item["id"].as_str()?.into(), title: text(item.get("title")?, 500), artist: text(&artist.into(), 300), album: text(&release["title"], 500),
            length: (item["length"].as_f64().unwrap_or(0.0) / 1000.0).round(), year: year(&release["date"]) })
    }).collect()
}

/// What to look for when the user typed nothing: "03 - Song" is "Song"
fn usual(song: &Song) -> (String, String) {
    let title = song.title.trim();
    let digits = title.bytes().take(3).take_while(u8::is_ascii_digit).count();
    let rest = title[digits..].trim_start();
    let title = if digits > 0 { rest.strip_prefix(['-', '.', '_']).map_or(title, str::trim_start) } else { title };
    (title.replace('_', " "), if song.artist == "Unknown artist" { String::new() } else { song.artist.trim().into() })
}

fn facts(song: &Song, typed: &str) -> Option<(String, Facts)> {
    let (title, artist) = usual(song);
    let usual = format!("{title} {artist}").trim().to_string();
    let typed: String = typed.trim().chars().take(200).collect();
    if typed.is_empty() || typed == usual {
        return (!usual.is_empty()).then(|| (usual, Facts { query: None, title, artist, album: if song.album == "Singles" { String::new() } else { song.album.clone() }, length: song.duration }));
    }
    Some((typed.clone(), Facts { query: Some(typed), length: song.duration, ..Facts::default() }))
}

fn musicbrainz_query(facts: &Facts) -> String {
    let quote = |text: &str| format!("\"{}\"", text.replace(['"', '\\'], " "));
    match &facts.query {
        // Signs would be read as commands
        Some(query) => query.chars().map(|letter| if letter.is_alphanumeric() { letter } else { ' ' }).collect(),
        None if facts.artist.is_empty() => format!("recording:{}", quote(&facts.title)),
        None => format!("recording:{} AND artist:{}", quote(&facts.title), quote(&facts.artist)),
    }
}

/// MusicBrainz allows one question a second
fn wait_for_turn() {
    static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
    let mut next = NEXT.lock().unwrap_or_else(|broken| broken.into_inner());
    let turn = next.unwrap_or_else(Instant::now).max(Instant::now());
    *next = Some(turn + Duration::from_secs(1));
    drop(next);
    std::thread::sleep(turn.saturating_duration_since(Instant::now()));
}

/// Songs that could be the one in the file, best first
pub fn search(core: &Core, song: &Song, typed: &str) -> Result<Value, String> {
    let (query, facts) = facts(song, typed).ok_or("Enter a song or artist to look up.")?;
    let deezer = ask(core, &format!("{DEEZER}/search?limit=15&q={}", encode(&query)), "Deezer").map(|data| from_deezer(&data));
    let mut problem = deezer.as_ref().err().cloned();
    let mut records = deezer.unwrap_or_default();
    if records.len() < 3 {
        wait_for_turn();
        match ask(core, &format!("{MUSICBRAINZ}?fmt=json&limit=10&query={}", encode(&musicbrainz_query(&facts))), "MusicBrainz") {
            Ok(data) => records.extend(from_musicbrainz(&data)),
            Err(why) => problem = problem.or(Some(why)),
        }
    }
    if let (true, Some(problem)) = (records.is_empty(), problem) {
        return Err(problem);
    }
    Ok(rank(&facts, records).into_iter().take(12).map(|record| json!({ "provider": record.provider, "id": record.id, "title": record.title, "artist": record.artist, "album": record.album, "duration": record.length, "year": record.year })).collect())
}

fn details_in(data: &Value) -> Value {
    let names: Vec<String> = data["contributors"].as_array().into_iter().flatten().map(|name| text(&name["name"], 100)).filter(|name| !name.is_empty()).collect();
    let year = Some(year(&data["album"]["release_date"])).filter(|year| *year > 0).unwrap_or(year(&data["release_date"]));
    let album_artist = Some(text(&data["album"]["artist"]["name"], 500)).filter(|name| !name.is_empty()).unwrap_or(text(&data["artist"]["name"], 500));
    json!({ "title": text(&data["title"], 500), "artist": if names.is_empty() { text(&data["artist"]["name"], 500) } else { names.join(", ") }, "album": text(&data["album"]["title"], 500), "year": year,
        "trackNumber": number(&data["track_position"], 999), "discNumber": number(&data["disk_number"], 99), "albumArtist": album_artist, "isrc": text(&data["isrc"], 20) })
}

/// Deezer's search leaves out the year and the number, but the page of a song has them
pub fn details(core: &Core, id: &str) -> Result<Value, String> {
    if id.is_empty() || id.len() > 20 || !id.bytes().all(|letter| letter.is_ascii_digit()) {
        return Err("Invalid match.".into());
    }
    ask(core, &format!("{DEEZER}/track/{id}"), "Deezer").map(|data| details_in(&data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_looked_for() {
        let song = Song { title: "03 - My_Song".into(), artist: "Ada".into(), album: "Singles".into(), duration: 100.0, ..Song::default() };
        let (query, found) = facts(&song, "").unwrap();
        assert_eq!((query.as_str(), found.title.as_str(), found.artist.as_str(), found.album.as_str()), ("My Song Ada", "My Song", "Ada", ""));
        assert_eq!(musicbrainz_query(&found), "recording:\"My Song\" AND artist:\"Ada\"");
        let (_, typed) = facts(&song, "other: song").unwrap();
        assert_eq!(musicbrainz_query(&typed), "other  song");
        assert!(facts(&Song { artist: "Unknown artist".into(), ..Song::default() }, " ").is_none());
        assert_eq!(usual(&Song { title: "99 Luftballons".into(), ..Song::default() }).0, "99 Luftballons");
        assert_eq!(encode("a b&ö"), "a%20b%26%C3%B6");
    }

    #[test]
    fn answers_are_read() {
        let deezer = json!({ "data": [{ "id": 3135556, "title": "Harder", "duration": 224, "artist": { "name": "Daft Punk" }, "album": { "title": "Discovery" } }, { "title": "no id" }] });
        let found = from_deezer(&deezer);
        assert_eq!((found.len(), found[0].id.as_str(), found[0].length), (1, "3135556", 224.0));
        let musicbrainz = json!({ "recordings": [{ "id": "a-b", "title": "Song", "length": 200400, "artist-credit": [{ "name": "A", "joinphrase": " & " }, { "name": "B" }], "releases": [{ "title": "Album", "date": "1999-01-02" }] }] });
        assert_eq!(from_musicbrainz(&musicbrainz)[0], Record { provider: "musicbrainz", id: "a-b".into(), title: "Song".into(), artist: "A & B".into(), album: "Album".into(), length: 200.0, year: 1999 });
        let track = json!({ "title": "Song", "contributors": [{ "name": "A" }, { "name": "B" }], "album": { "title": "Album", "release_date": "2001-03-07" }, "artist": { "name": "A" }, "track_position": 4, "disk_number": 1, "isrc": "GBDUW0000059" });
        assert_eq!(details_in(&track), json!({ "title": "Song", "artist": "A, B", "album": "Album", "year": 2001, "trackNumber": 4, "discNumber": 1, "albumArtist": "A", "isrc": "GBDUW0000059" }));
    }
}
