//! YouTube Music: searching, suggestions, artists, albums and similar songs.
//! The reading of its answers follows today's `src/search.cjs` and `rust/core/tests/related.cjs`.

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use timbre_library::{AlbumPage, AlbumRef, ArtistPage, ArtistRef, Found, Kind, Song};

const BROWSER: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36";
/// YouTube Music's own filter for "artists only"
const ARTISTS_ONLY: &str = "EgWKAQIgAWoKEAkQChAFEAMQBA%3D%3D";
const PICTURE_HOSTS: [&str; 4] = ["i.ytimg.com", "lh3.googleusercontent.com", "yt3.ggpht.com", "yt3.googleusercontent.com"];
const NO_ARTIST: &str = "YouTube Music has no page for this artist.";
const UNAVAILABLE: &str = "Music search is temporarily unavailable. Please retry.";

type Result<T> = std::result::Result<T, String>;

// What the ids look like

fn is_id(text: &str, start: &str, rest: std::ops::RangeInclusive<usize>) -> bool {
    text.strip_prefix(start).is_some_and(|end| rest.contains(&end.len()) && end.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}
pub fn is_song(id: &str) -> bool {
    is_id(id, "", 11..=11)
}
fn is_artist(id: &str) -> bool {
    is_id(id, "UC", 22..=22)
}
fn is_album(id: &str) -> bool {
    is_id(id, "MPREb_", 5..=40)
}
fn is_list(id: &str) -> bool {
    is_id(id, "VL", 5..=80)
}

/// The song a pasted link leads to
pub fn song_in_link(text: &str) -> Option<String> {
    let rest = text.trim().strip_prefix("https://").or_else(|| text.trim().strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/')?;
    let id = match host.to_lowercase().as_str() {
        "youtu.be" => path.split(['?', '#', '/']).next()?,
        "youtube.com" | "www.youtube.com" | "music.youtube.com" | "m.youtube.com" => path.split_once('?')?.1.split(['&', '#']).find_map(|part| part.strip_prefix("v="))?,
        _ => return None,
    };
    is_song(id).then(|| id.into())
}

// Finding things in YouTube's answers

/// Every value with this name, however deep, in the order they come
fn collect<'a>(value: &'a Value, key: &str, found: &mut Vec<&'a Value>) {
    match value {
        Value::Object(fields) => {
            found.extend(fields.get(key).filter(|v| !v.is_null()));
            fields.values().for_each(|child| collect(child, key, found));
        }
        Value::Array(items) => items.iter().for_each(|child| collect(child, key, found)),
        _ => {}
    }
}

fn all<'a>(value: &'a Value, key: &str) -> Vec<&'a Value> {
    let mut found = Vec::new();
    collect(value, key, &mut found);
    found
}

/// The first thing with one of these names. The names are looked for in turn.
fn first<'a>(value: &'a Value, keys: &[&str]) -> &'a Value {
    keys.iter().find_map(|key| all(value, key).first().copied()).unwrap_or(&Value::Null)
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}
fn str(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}
fn cut(text: &str, length: usize) -> String {
    text.chars().take(length).collect()
}
fn text_of(value: &Value) -> String {
    let runs: String = list(&value["runs"]).iter().map(|run| str(&run["text"])).collect();
    if runs.is_empty() { str(&value["simpleText"]).into() } else { runs }
}

fn is_picture(address: &str) -> bool {
    address.strip_prefix("https://").and_then(|rest| rest.split_once('/')).is_some_and(|(host, _)| PICTURE_HOSTS.contains(&host))
}
/// The largest picture, which comes last
fn picture_of(value: &Value) -> String {
    all(value, "thumbnails").into_iter().flat_map(list).map(|t| str(&t["url"])).rfind(|address| is_picture(address)).unwrap_or("").into()
}

fn page_id(run: &Value) -> &str {
    str(&run["navigationEndpoint"]["browseEndpoint"]["browseId"])
}
fn page_type(run: &Value) -> &str {
    str(&run["navigationEndpoint"]["browseEndpoint"]["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]["pageType"])
}

/// "4:05" or "1:02:03" in seconds
fn seconds(text: &str) -> Option<u32> {
    let parts: Vec<&str> = text.split(':').collect();
    let good = (2..=3).contains(&parts.len()) && parts[1..].iter().all(|p| p.len() == 2);
    good.then(|| parts.iter().try_fold(0u32, |sum, part| sum.checked_mul(60)?.checked_add(part.parse().ok()?))).flatten()
}

/// A year on its own, as in "Album • 1999"
fn year_in(text: &str) -> String {
    let words = text.split(|c: char| !c.is_alphanumeric() && c != '_');
    words.filter(|w| is_year(w)).map(String::from).next().unwrap_or_default()
}
fn is_year(text: &str) -> bool {
    text.len() == 4 && (text.starts_with("19") || text.starts_with("20")) && text.bytes().all(|b| b.is_ascii_digit())
}

fn columns(item: &Value) -> Vec<&Value> {
    list(&item["flexColumns"]).iter().map(|column| &column["musicResponsiveListItemFlexColumnRenderer"]["text"]).collect()
}

fn songs_in(data: &Value) -> Vec<Song> {
    // Songs listed under an artist's own card do not repeat the artist's name
    let mut under: HashMap<*const Value, &Value> = HashMap::new();
    let cards = all(data, "musicCardShelfRenderer");
    for card in &cards {
        let lead = &card["title"]["runs"][0];
        if is_artist(page_id(lead)) {
            under.extend(all(&card["contents"], "musicResponsiveListItemRenderer").into_iter().map(|item| (item as *const Value, lead)));
        }
    }
    // The best match comes in a card, not in a row
    let best: Vec<Value> = cards
        .iter()
        .map(|card| {
            let own = list(&card["title"]["runs"]).iter().map(|run| &run["navigationEndpoint"]["watchEndpoint"]["videoId"]).find(|id| id.is_string());
            let id = Some(&card["onTap"]["watchEndpoint"]["videoId"]).filter(|id| id.is_string()).or(own);
            let column = |text: &Value| json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": text } });
            json!({ "playlistItemData": { "videoId": id }, "flexColumns": [column(&card["title"]), column(&card["subtitle"])] })
        })
        .collect();
    let (mut seen, mut songs) = (HashSet::new(), Vec::new());
    for item in best.iter().chain(all(data, "musicResponsiveListItemRenderer")) {
        let columns: Vec<&[Value]> = columns(item).into_iter().map(|text| list(&text["runs"])).collect();
        let title_runs = columns.first().copied().unwrap_or(&[]);
        let places = [&item["playlistItemData"]["videoId"], &item["navigationEndpoint"]["watchEndpoint"]["videoId"], title_runs.first().map_or(&Value::Null, |run| &run["navigationEndpoint"]["watchEndpoint"]["videoId"])];
        let id = places.into_iter().map(str).find(|id| !id.is_empty()).unwrap_or("");
        let title: String = title_runs.iter().map(|run| str(&run["text"])).collect();
        if !is_song(id) || title.is_empty() || seen.contains(id) {
            continue;
        }
        let rest: Vec<&Value> = columns.iter().skip(1).flat_map(|runs| runs.iter()).collect();
        let mut artists: Vec<&Value> = rest.iter().filter(|run| matches!(page_type(run), "MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL")).copied().collect();
        if artists.is_empty() {
            artists.extend(under.get(&(item as *const Value)));
        }
        let album = rest.iter().find(|run| page_type(run) == "MUSIC_PAGE_TYPE_ALBUM");
        let fixed = list(&item["fixedColumns"]).iter().flat_map(|column| list(&column["musicResponsiveListItemFixedColumnRenderer"]["text"]["runs"]));
        let names: Vec<&str> = artists.iter().map(|run| str(&run["text"])).collect();
        let artwork = Some(picture_of(&item["thumbnail"])).filter(|p| !p.is_empty()).unwrap_or_else(|| still(id));
        let mut song = Song {
            id: id.into(),
            kind: Kind::Youtube,
            title: cut(&title, 500),
            artist: if names.is_empty() { "YouTube Music".into() } else { names.join(", ") },
            artist_id: artists.first().map_or("", |run| page_id(run)).into(),
            album: album.map_or("", |run| str(&run["text"])).into(),
            duration: rest.iter().copied().chain(fixed).find_map(|run| seconds(str(&run["text"]))).unwrap_or(0).into(),
            artwork,
            ..Song::default()
        };
        let by: Vec<Value> = artists.iter().map(|run| json!({ "name": str(&run["text"]), "id": page_id(run) })).collect();
        song.other.insert("artists".into(), by.into());
        song.other.insert("albumId".into(), album.map_or("", |run| page_id(run)).into());
        seen.insert(id.to_string());
        songs.push(song);
    }
    songs.truncate(50);
    songs
}

fn still(id: &str) -> String {
    format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")
}

fn artists_in(data: &Value) -> Vec<ArtistRef> {
    let mut artists: Vec<ArtistRef> = Vec::new();
    for item in all(data, "musicResponsiveListItemRenderer") {
        let (id, name) = (page_id(item), columns(item).first().map(|c| text_of(c)).unwrap_or_default());
        if is_artist(id) && !name.is_empty() && artists.iter().all(|a| a.id != id) {
            artists.push(ArtistRef { id: id.into(), name: cut(&name, 300), artwork: picture_of(&item["thumbnail"]), ..ArtistRef::default() });
        }
    }
    artists.truncate(20);
    artists
}

fn named(answer: &Value, name: &str) -> Result<ArtistRef> {
    let name = name.trim().to_lowercase();
    artists_in(answer).into_iter().find(|a| a.name.to_lowercase() == name).ok_or(NO_ARTIST.into())
}

/// A search shows small pictures, 120 pixels wide, and a page a banner of 2880. Google makes them in the size that the address asks for.
fn square(picture: &str) -> String {
    let Some((start, size)) = picture.rsplit_once("=w") else { return picture.into() };
    let mut parts = size.splitn(3, '-');
    let number = |part: Option<&str>| part.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if !number(parts.next()) || !number(parts.next().and_then(|part| part.strip_prefix('h'))) {
        return picture.into();
    }
    format!("{start}=w544-h544{}", parts.next().map(|rest| format!("-{rest}")).unwrap_or_default())
}

/// Whose song this is, from what YouTube Music shows while it plays
fn artist_of(answer: &Value, song: &str) -> Option<String> {
    let playing = all(answer, "playlistPanelVideoRenderer").into_iter().find(|item| str(&item["videoId"]) == song)?;
    let runs = [&playing["longBylineText"]["runs"], &playing["shortBylineText"]["runs"]];
    runs.into_iter().flat_map(list).map(page_id).find(|id| is_artist(id)).map(String::from)
}

fn album_row(id: &str, title: &str, runs: &[&Value], thumbnail: &Value) -> AlbumRef {
    let by: Vec<&&Value> = runs.iter().filter(|run| is_artist(page_id(run))).collect();
    let names: Vec<&str> = by.iter().map(|run| str(&run["text"])).collect();
    AlbumRef {
        id: id.into(),
        title: cut(title, 500),
        artist: if names.is_empty() { "Various Artists".into() } else { names.join(", ") },
        artist_id: by.first().map_or("", |run| page_id(run)).into(),
        year: runs.iter().map(|run| str(&run["text"])).find(|t| is_year(t)).unwrap_or("").into(),
        artwork: picture_of(thumbnail),
    }
}

/// Everything an ordinary search found. The best match is a card, the rest are rows.
fn found_in(data: &Value) -> Found<Song> {
    let (mut artists, mut albums) = (Vec::<ArtistRef>::new(), Vec::<AlbumRef>::new());
    for card in all(data, "musicCardShelfRenderer") {
        let (lead, thumbnail) = (&card["title"]["runs"][0], &card["thumbnail"]);
        let (id, name) = (page_id(lead), str(&lead["text"]));
        if is_artist(id) {
            artists.push(ArtistRef { id: id.into(), name: cut(name, 300), artwork: picture_of(thumbnail), ..ArtistRef::default() });
        } else if is_album(id) {
            albums.push(album_row(id, name, &list(&card["subtitle"]["runs"]).iter().collect::<Vec<_>>(), thumbnail));
        }
    }
    for artist in artists_in(data) {
        if artists.iter().all(|a| a.id != artist.id) {
            artists.push(artist);
        }
    }
    for item in all(data, "musicResponsiveListItemRenderer") {
        let (id, columns) = (page_id(item), columns(item));
        let title = columns.first().map(|c| text_of(c)).unwrap_or_default();
        if is_album(id) && !title.is_empty() && albums.iter().all(|a| a.id != id) {
            let runs: Vec<&Value> = columns.iter().skip(1).flat_map(|c| list(&c["runs"])).collect();
            albums.push(album_row(id, &title, &runs, &item["thumbnail"]));
        }
    }
    Found { songs: songs_in(data), artists, albums }
}

fn suggestions_in(data: &Value) -> Vec<String> {
    let mut terms: Vec<String> = Vec::new();
    for item in all(data, "searchSuggestionRenderer") {
        let query = str(&item["navigationEndpoint"]["searchEndpoint"]["query"]);
        let term = cut(&if query.is_empty() { text_of(&item["suggestion"]) } else { query.into() }, 300);
        if !term.is_empty() && !terms.contains(&term) {
            terms.push(term);
        }
    }
    terms.truncate(7);
    terms
}

fn artist_page_in(data: &Value, id: &str) -> ArtistPage<Song> {
    let header = first(data, &["musicImmersiveHeaderRenderer", "musicVisualHeaderRenderer", "musicResponsiveHeaderRenderer", "musicDetailHeaderRenderer"]);
    let shelf = first(data, &["musicShelfRenderer"]);
    let name = cut(&text_of(&header["title"]), 300);
    let more = [&shelf["bottomEndpoint"]["browseEndpoint"]["browseId"], &shelf["title"]["runs"][0]["navigationEndpoint"]["browseEndpoint"]["browseId"]];
    let mut page = ArtistPage {
        listeners: cut(&text_of(&header["monthlyListenerCount"]), 100),
        artwork: picture_of(header),
        more_songs: more.into_iter().map(str).find(|id| is_list(id)).unwrap_or("").into(),
        ..ArtistPage::default()
    };
    let mut seen = HashSet::new();
    for row in all(data, "musicCarouselShelfRenderer") {
        let kind = text_of(&row["header"]["musicCarouselShelfBasicHeaderRenderer"]["title"]).to_lowercase();
        let single = kind.contains("single") || kind.split(|c: char| !c.is_alphanumeric()).any(|w| w == "ep" || w == "eps");
        for item in list(&row["contents"]) {
            let item = &item["musicTwoRowItemRenderer"];
            let (id, title, artwork) = (page_id(item), cut(&text_of(&item["title"]), 500), picture_of(&item["thumbnailRenderer"]));
            if title.is_empty() || !(is_artist(id) || is_album(id)) || !seen.insert(id) {
                continue;
            }
            if is_artist(id) {
                page.similar.push(ArtistRef { id: id.into(), name: title, artwork, ..ArtistRef::default() });
            } else {
                let album = AlbumRef { id: id.into(), title, artist: name.clone(), artist_id: String::new(), year: year_in(&text_of(&item["subtitle"])), artwork };
                if single { page.singles.push(album) } else { page.albums.push(album) }
            }
        }
    }
    let about = text_of(&first(data, &["musicDescriptionShelfRenderer"])["description"]);
    page.description = cut(&if about.is_empty() { text_of(&header["description"]) } else { about }, 5000);
    page.songs = songs_in(shelf).into_iter().map(|song| song_by(song, &name, id)).collect();
    page.name = name;
    page
}

/// Fills in the artist where a row leaves it out
fn song_by(mut song: Song, artist: &str, id: &str) -> Song {
    if song.artist == "YouTube Music" {
        song.artist = artist.into();
    }
    if song.artist_id.is_empty() {
        song.artist_id = id.into();
    }
    song
}

fn album_page_in(data: &Value, id: &str) -> AlbumPage<Song> {
    let header = first(data, &["musicResponsiveHeaderRenderer", "musicDetailHeaderRenderer"]);
    let strap = &header["straplineTextOne"];
    let runs: Vec<&Value> = list(&strap["runs"]).iter().chain(list(&header["subtitle"]["runs"])).collect();
    let mut album = album_row(id, &text_of(&header["title"]), &runs, &header["thumbnail"]);
    if album.artist_id.is_empty() && !text_of(strap).is_empty() {
        album.artist = text_of(strap);
    }
    let shelves = Value::Array(all(data, "musicShelfRenderer").into_iter().cloned().collect());
    let song = |(at, song): (usize, Song)| {
        let mut song = song_by(song, &album.artist, &album.artist_id);
        song.album = album.title.clone();
        song.year = album.year.parse().unwrap_or(0.0);
        song.track_number = at as f64 + 1.0;
        if !album.artwork.is_empty() {
            song.artwork = album.artwork.clone();
        }
        song
    };
    AlbumPage { songs: songs_in(&shelves).into_iter().enumerate().map(song).collect(), album }
}

/// Where a song keeps YouTube's whole line below its title, such as "Queen • 2.1B views • 14M likes"
pub const BYLINE: &str = "byline";

/// Who a line like that names. None if it is something else, such as just a name.
pub fn artist_in(line: &str) -> Option<&str> {
    let (name, rest) = line.split_once(" • ")?;
    let last = rest.rsplit(" • ").next()?;
    let counted = ["view", "views", "like", "likes", "play", "plays"].iter().any(|what| last.rsplit_once(' ').is_some_and(|(n, word)| word == *what && n.starts_with(|c: char| c.is_ascii_digit())));
    (!name.trim().is_empty() && (counted || is_year(last))).then(|| name.trim())
}

/// The line below the title on the lock screen: as much as is known
pub fn byline(song: &Song) -> &str {
    song.other.get(BYLINE).and_then(Value::as_str).filter(|line| !line.is_empty()).unwrap_or(&song.artist)
}

/// The songs YouTube Music would play next, without the ones before them twice
fn radio_in(data: &Value) -> Vec<Song> {
    let panel = all(data, "playlistPanelVideoRenderer").into_iter().filter(|item| item["isPlayable"] != false && is_song(str(&item["videoId"]))).map(|item| {
        let (id, by) = (str(&item["videoId"]), text_of(&item["longBylineText"]));
        let by = if by.is_empty() { text_of(&item["shortBylineText"]) } else { by };
        // "Artist • Album • 2019" as pieces that lead to their pages, which today's app shows as one text
        let runs: Vec<&Value> = list(&item["longBylineText"]["runs"]).iter().collect();
        let artists: Vec<&&Value> = runs.iter().filter(|run| is_artist(page_id(run))).collect();
        let album = runs.iter().find(|run| is_album(page_id(run)));
        let names: Vec<&str> = artists.iter().map(|run| str(&run["text"])).collect();
        let mut song = Song {
            id: id.into(),
            title: text_of(&item["title"]),
            artist: if !names.is_empty() { names.join(", ") } else if by.is_empty() { "YouTube Music".into() } else { by.clone() },
            artist_id: artists.first().map_or("", |run| page_id(run)).into(),
            album: album.map_or("", |run| str(&run["text"])).into(),
            duration: seconds(&text_of(&item["lengthText"])).unwrap_or(0).into(),
            artwork: still(id),
            ..Song::default()
        };
        song.other.insert(BYLINE.into(), by.into());
        song.other.insert("albumId".into(), album.map_or("", |run| page_id(run)).into());
        song
    });
    let mut seen = HashSet::new();
    songs_in(data).into_iter().chain(panel).filter(|song| !song.title.is_empty() && seen.insert(song.id.clone())).collect()
}

/// Asks YouTube Music, and keeps its answers for a while
pub struct Music {
    http: reqwest::Client,
    /// The version of YouTube's own web app, and until when to go without
    version: Mutex<(Option<String>, Option<Instant>)>,
    kept: Mutex<HashMap<String, (Instant, Value)>>,
}

impl Music {
    pub fn new(http: reqwest::Client) -> Music {
        Music { http, version: Mutex::default(), kept: Mutex::default() }
    }

    /// Google also accepts versions well over a year old, so a recent date is enough when its page gives none.
    async fn version(&self) -> String {
        let fallback = || format!("1.{}.01.00", date(SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().saturating_sub(7 * 86400)));
        {
            let known = self.version.lock().unwrap();
            if let Some(version) = &known.0 {
                return version.clone();
            }
            if known.1.is_some_and(|until| until > Instant::now()) {
                return fallback();
            }
        }
        let ask = async {
            let page = self.http.get("https://music.youtube.com").header("User-Agent", BROWSER).timeout(Duration::from_secs(5)).send().await.ok()?.text().await.ok()?;
            let rest = page.split_once("\"INNERTUBE_CLIENT_VERSION\"")?.1.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
            Some(rest.split_once('"')?.0.to_string())
        };
        let found = ask.await;
        *self.version.lock().unwrap() = (found.clone(), Some(Instant::now() + Duration::from_secs(600)));
        found.unwrap_or_else(fallback)
    }

    /// Tries once more after a lost connection or a version that is no longer accepted. The second try
    /// gets the time that is left, so an unreachable service is reported within seconds.
    async fn ask(&self, what: &str, question: Value, patience: u64) -> Result<Value> {
        let deadline = Instant::now() + Duration::from_secs(patience + 7);
        for last in [false, true] {
            let mut body = json!({ "context": { "client": { "clientName": "WEB_REMIX", "clientVersion": self.version().await, "hl": "en", "gl": "GB" } } });
            if let (Some(body), Some(question)) = (body.as_object_mut(), question.as_object()) {
                body.extend(question.clone());
            }
            let time = Duration::from_secs(patience).min(deadline.saturating_duration_since(Instant::now())).max(Duration::from_millis(1));
            let request = self.http.post(format!("https://music.youtube.com/youtubei/v1/{what}?prettyPrint=false"));
            let answer = request.header("User-Agent", BROWSER).header("Origin", "https://music.youtube.com").timeout(time).json(&body).send().await;
            let answer = match answer {
                Ok(answer) => (answer.status(), answer.bytes().await),
                Err(_) if last => return Err("YouTube Music could not be reached. Check your connection and try again.".into()),
                Err(_) => continue,
            };
            match answer {
                (status, Ok(bytes)) if status.is_success() => return serde_json::from_slice(&bytes).ok().filter(|v: &Value| v["error"].is_null()).ok_or(UNAVAILABLE.into()),
                (status, _) if status == 400 && !last => *self.version.lock().unwrap() = (None, None),
                (_, Err(_)) if !last => {}
                (_, Err(_)) => return Err("YouTube Music could not be reached. Check your connection and try again.".into()),
                _ => return Err(UNAVAILABLE.into()),
            }
        }
        Err(UNAVAILABLE.into())
    }

    /// The answer itself, kept as it came
    async fn keep(&self, what: &str, question: Value, patience: u64, minutes: u64) -> Result<Value> {
        let key = format!("{what} {question}");
        if let Some((until, answer)) = self.kept.lock().unwrap().get(&key) {
            if *until > Instant::now() {
                return Ok(answer.clone());
            }
        }
        let answer = self.ask(what, question, patience).await?;
        let mut kept = self.kept.lock().unwrap();
        if kept.len() >= 20 {
            let oldest = kept.iter().min_by_key(|(_, (until, _))| *until).map(|(key, _)| key.clone());
            oldest.and_then(|key| kept.remove(&key));
        }
        kept.insert(key, (Instant::now() + Duration::from_secs(minutes * 60), answer.clone()));
        Ok(answer)
    }

    pub async fn search(&self, words: &str) -> Result<Found<Song>> {
        let words = tidy(words)?;
        Ok(found_in(&self.keep("search", json!({ "query": words }), 8, 5).await?))
    }

    pub async fn suggest(&self, words: &str) -> Result<Vec<String>> {
        Ok(suggestions_in(&self.keep("music/get_search_suggestions", json!({ "input": tidy(words)? }), 8, 5).await?))
    }

    pub async fn artist_page(&self, artist: &ArtistRef) -> Result<ArtistPage<Song>> {
        let sure = if is_artist(&artist.id) { Some(artist.id.clone()) } else { self.artist_of_song(&artist.song).await? };
        let id = if let Some(id) = &sure {
            id.clone()
        } else {
            let question = json!({ "query": tidy(&artist.name)?, "params": ARTISTS_ONLY });
            named(&self.keep("search", question, 8, 5).await?, &artist.name)?.id
        };
        let page = artist_page_in(&self.keep("browse", json!({ "browseId": id }), 10, 30).await?, &id);
        if page.name.is_empty() { Err(NO_ARTIST.into()) } else { Ok(ArtistPage { id: sure.unwrap_or_default(), ..page }) }
    }

    async fn artist_of_song(&self, song: &str) -> Result<Option<String>> {
        if !is_song(song) {
            return Ok(None);
        }
        Ok(artist_of(&self.ask("next", json!({ "videoId": song, "isAudioOnly": true }), 10).await?, song))
    }

    /// Just the artist's photo, or no picture if there is none. A search has it already, which is quicker than the whole page.
    ///
    /// The name alone isn't enough: today's app saved some as "Queen • 2.1B views • 14M likes", others are
    /// "Eminem, Rihanna", and several artists share one name. The answer has an id only if more than the name led to it.
    pub async fn artist_face(&self, artist: &ArtistRef) -> Result<ArtistRef> {
        let id = if is_artist(&artist.id) { Some(artist.id.clone()) } else { self.artist_of_song(&artist.song).await? };
        let artist = &ArtistRef { id: id.unwrap_or_default(), ..artist.clone() };
        // Not kept, as a library full of artists would push out what the user looked for
        let answer = self.ask("search", json!({ "query": tidy(&artist.name)?, "params": ARTISTS_ONLY }), 8).await?;
        if let Ok(found) = named(&answer, &artist.name) {
            let same = !is_artist(&artist.id) || found.id == artist.id;
            if same && !found.artwork.is_empty() {
                return Ok(ArtistRef { id: artist.id.clone(), artwork: square(&found.artwork), ..found });
            }
        }
        match self.artist_page(&ArtistRef { song: String::new(), ..artist.clone() }).await {
            Ok(page) => Ok(ArtistRef { id: page.id, name: page.name, artwork: square(&page.artwork), ..ArtistRef::default() }),
            Err(none) if none == NO_ARTIST => Ok(artist.clone()),
            Err(error) => Err(error),
        }
    }

    pub async fn artist_songs(&self, id: &str) -> Result<Vec<Song>> {
        if !is_list(id) {
            return Err("This artist has no longer song list.".into());
        }
        let data = self.keep("browse", json!({ "browseId": id }), 10, 30).await?;
        Ok(songs_in(&Value::Array(all(&data, "musicPlaylistShelfRenderer").into_iter().cloned().collect())))
    }

    pub async fn album_page(&self, id: &str) -> Result<AlbumPage<Song>> {
        if !is_album(id) {
            return Err("This album is not available.".into());
        }
        let page = album_page_in(&self.keep("browse", json!({ "browseId": id }), 10, 30).await?, id);
        if page.songs.is_empty() { Err("This album has no songs you can play.".into()) } else { Ok(page) }
    }

    /// Songs like this one: YouTube Music's own radio, or else a search
    pub async fn related(&self, song: &Song) -> Result<Vec<Song>> {
        let id = if song.kind == Kind::Youtube { &song.id } else { &song.source_id };
        if song.book || !is_song(id) {
            return Ok(Vec::new());
        }
        let question = json!({ "videoId": id, "playlistId": format!("RDAMVM{id}"), "isAudioOnly": true, "enablePersistentPlaylistPanel": true });
        let mut songs = self.ask("next", question, 15).await.map(|data| radio_in(&data)).unwrap_or_default();
        songs.retain(|s| s.id != *id);
        if songs.is_empty() {
            songs = self.search(&format!("{} {}", song.artist, song.title)).await?.songs;
            songs.retain(|s| s.id != *id);
        }
        songs.truncate(25);
        Ok(songs)
    }
}

fn tidy(words: &str) -> Result<String> {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.is_empty() || words.encode_utf16().count() > 300 { Err("Enter a song or artist (up to 300 characters).".into()) } else { Ok(words) }
}

/// "20261221" from seconds since 1970
fn date(seconds: u64) -> String {
    let days = (seconds / 86400) as i64 + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36524 - day / 146_096) / 365;
    let rest = day - (365 * year + year / 4 - year / 100);
    let shifted = (5 * rest + 2) / 153;
    let (month, day) = (if shifted < 10 { shifted + 3 } else { shifted - 9 }, rest - (153 * shifted + 2) / 5 + 1);
    format!("{:04}{month:02}{day:02}", year + era * 400 + i64::from(month <= 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads an answer with today's code and with this, from the same file.
    /// `node rust/core/tests/today.cjs` writes what today's code makes of the answers in tests/answers.
    #[test]
    fn reads_answers_as_todays_app_does() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/answers");
        let read = |name: &str| -> Value { serde_json::from_slice(&std::fs::read(folder.join(name)).unwrap()).unwrap() };
        let expected = read("expected.json");
        // Only what today's code says: the types here hold more fields
        fn same(today: &Value, now: &Value, place: &str) {
            match (today, now) {
                (Value::Object(a), b) => a.iter().for_each(|(key, value)| same(value, &b[key], &format!("{place}.{key}"))),
                (Value::Array(a), Value::Array(b)) => {
                    assert_eq!(a.len(), b.len(), "{place}: number of entries");
                    a.iter().zip(b).enumerate().for_each(|(i, (a, b))| same(a, b, &format!("{place}[{i}]")));
                }
                (Value::Number(a), Value::Number(b)) => assert_eq!(a.as_f64(), b.as_f64(), "{place}"),
                (a, Value::Number(b)) if a == "" => assert_eq!(b.as_f64(), Some(0.0), "{place}"),
                (Value::String(a), Value::Number(b)) => assert_eq!(a.parse().ok(), b.as_f64(), "{place}"),
                (a, b) => assert_eq!(a, b, "{place}"),
            }
        }
        let look = |name: &str, now: Value| same(&expected[name], &now, name);
        look("search", json!(found_in(&read("search.json"))));
        look("suggest", json!(suggestions_in(&read("suggest.json"))));
        look("artist", json!(artist_page_in(&read("artist.json"), "UC0123456789012345678901")));
        look("album", json!(album_page_in(&read("album.json"), "MPREb_abcdefghijk")));
        let radio: Vec<String> = radio_in(&read("next.json")).into_iter().map(|s| s.id).collect();
        look("radio", json!(radio));
        for name in ["search", "suggest", "artist", "album", "radio"] {
            assert!(expected[name].to_string().len() > 40, "{name} is not empty");
        }
    }

    #[test]
    fn a_song_from_the_radio_has_its_artist_and_album_apart() {
        let to = |text: &str, id: &str| json!({ "text": text, "navigationEndpoint": { "browseEndpoint": { "browseId": id } } });
        let artist = format!("UC{}", "a".repeat(22));
        let data = json!({ "playlistPanelVideoRenderer": { "videoId": "dQw4w9WgXcQ", "title": { "runs": [{ "text": "Song" }] }, "lengthText": { "runs": [{ "text": "3:33" }] },
            "longBylineText": { "runs": [to("Band", &artist), { "text": " • " }, to("Record", "MPREb_record1"), { "text": " • " }, { "text": "1999" }] } } });
        let songs = radio_in(&data);
        assert_eq!((songs[0].artist.as_str(), songs[0].album.as_str(), songs[0].duration), ("Band", "Record", 213.0));
        assert_eq!(byline(&songs[0]), "Band • Record • 1999");
    }

    #[test]
    fn the_lock_screen_tells_views_and_likes() {
        let artist = json!({ "text": "Queen", "navigationEndpoint": { "browseEndpoint": { "browseId": format!("UC{}", "a".repeat(22)) } } });
        let data = json!({ "playlistPanelVideoRenderer": { "videoId": "fJ9rUzIMcZQ", "title": { "runs": [{ "text": "Bohemian Rhapsody" }] }, "lengthText": { "runs": [{ "text": "6:00" }] },
            "longBylineText": { "runs": [artist, { "text": " • " }, { "text": "2.1B views" }, { "text": " • " }, { "text": "14M likes" }] } } });
        let song = radio_in(&data).remove(0);
        assert_eq!(song.artist, "Queen", "the artist stays apart, for Last.fm and the artist's page");
        assert_eq!(byline(&song), "Queen • 2.1B views • 14M likes");
        // The screens hand songs back as text
        let back: Song = serde_json::from_value(json!(song)).unwrap();
        assert_eq!(byline(&back), "Queen • 2.1B views • 14M likes");
        assert_eq!(byline(&Song { artist: "Someone".into(), ..Song::default() }), "Someone");
    }

    #[test]
    fn links_lead_to_their_song() {
        for link in ["https://youtu.be/dQw4w9WgXcQ?t=3", "https://music.youtube.com/watch?v=dQw4w9WgXcQ&si=x", "https://www.youtube.com/watch?list=a&v=dQw4w9WgXcQ"] {
            assert_eq!(song_in_link(link).as_deref(), Some("dQw4w9WgXcQ"), "{link}");
        }
        for other in ["https://evil.test/watch?v=dQw4w9WgXcQ", "dQw4w9WgXcQ", "https://youtu.be/short", "https://youtu.be/"] {
            assert_eq!(song_in_link(other), None, "{other}");
        }
    }

    #[test]
    fn small_readings() {
        assert_eq!([seconds("4:05"), seconds("1:02:03"), seconds("405"), seconds("4:5"), seconds("a:05")], [Some(245), Some(3723), None, None, None]);
        assert_eq!([year_in("Album • 1999"), year_in("12019"), year_in("2001")], ["1999", "", "2001"]);
        assert_eq!([date(0), date(951_782_400), date(1_798_761_599)], ["19700101", "20000229", "20261231"]);
        assert!(is_picture("https://i.ytimg.com/a") && !is_picture("https://i.ytimg.com.evil.test/a") && !is_picture("http://i.ytimg.com/a"));
    }

    #[test]
    fn an_artists_photo_is_found_by_the_whole_name_and_large_enough() {
        let row = |id: &str, name: &str| json!({ "musicResponsiveListItemRenderer": {
            "navigationEndpoint": { "browseEndpoint": { "browseId": id } },
            "thumbnail": { "thumbnails": [{ "url": "https://yt3.googleusercontent.com/a=w60-h60-p" }, { "url": "https://yt3.googleusercontent.com/a=w120-h120-p-l90-rj" }] },
            "flexColumns": [{ "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": name }] } } }] } });
        let answer = json!([row("UC0123456789012345678901", "Queen Naija"), row("UC0123456789012345678902", "Queen")]);
        let found = named(&answer, " queen").unwrap();
        assert_eq!(found.id, "UC0123456789012345678902");
        assert_eq!(square(&found.artwork), "https://yt3.googleusercontent.com/a=w544-h544-p-l90-rj");
        assert!(named(&answer, "Que").is_err());
    }

    #[test]
    fn pictures_get_one_size() {
        assert_eq!(square("https://yt3.googleusercontent.com/a=w2880-h1200-p-l90-rj"), "https://yt3.googleusercontent.com/a=w544-h544-p-l90-rj");
        assert_eq!(square("https://yt3.googleusercontent.com/a=w120-h120"), "https://yt3.googleusercontent.com/a=w544-h544");
        for other in ["https://yt3.googleusercontent.com/a=s176-c-k-c0x00ffffff-no-rj", "https://i.ytimg.com/vi/abc/hqdefault.jpg", "https://i.ytimg.com/a=wide-high", ""] {
            assert_eq!(square(other), other);
        }
    }

    #[test]
    fn a_line_names_its_artist() {
        for line in ["Queen • 2.1B views • 14M likes", "Queen • 1 view", "Queen • A Night at the Opera • 1975"] {
            assert_eq!(artist_in(line), Some("Queen"), "{line}");
        }
        for other in ["Queen", "Day • Night", "Love • many views", " • 5 views", ""] {
            assert_eq!(artist_in(other), None, "{other}");
        }
    }

    /// Songs that today's app added through autoplay know their artist only as "Queen • 2.1B views • 14M likes"
    #[test]
    fn a_song_leads_to_its_artist() {
        let by = |id: &str| json!({ "runs": [{ "text": "Queen", "navigationEndpoint": { "browseEndpoint": { "browseId": id } } }, { "text": " • " }, { "text": "2.1B views" }] });
        let answer = json!({ "contents": [
            { "playlistPanelVideoRenderer": { "videoId": "other123456", "longBylineText": by("UC0123456789012345678901") } },
            { "playlistPanelVideoRenderer": { "videoId": "fJ9rUzIMcZQ", "longBylineText": by("MPREb_01234567"), "shortBylineText": by("UC0123456789012345678902") } },
        ] });
        assert_eq!(artist_of(&answer, "fJ9rUzIMcZQ").as_deref(), Some("UC0123456789012345678902"));
        assert_eq!(artist_of(&answer, "missing1234"), None);
    }
}
