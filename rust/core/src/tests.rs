//! Plays made-up tones through everything but the phone's own sound output

use super::*;
use crate::player::Around;
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;
use timbre_library::Playing;

const RATE: u32 = 8000;

/// A WAV file with one steady level, so the level heard says which song it is
fn tone(folder: &Path, name: &str, seconds: f64, level: i16) -> PathBuf {
    let count = (seconds * f64::from(RATE)) as u32;
    let mut bytes = Vec::new();
    let mut put = |part: &[u8]| bytes.extend_from_slice(part);
    put(b"RIFF");
    put(&(36 + count * 4).to_le_bytes());
    put(b"WAVEfmt ");
    put(&16u32.to_le_bytes());
    for half in [1u16, 2] {
        put(&half.to_le_bytes());
    }
    put(&RATE.to_le_bytes());
    put(&(RATE * 4).to_le_bytes());
    for half in [4u16, 16] {
        put(&half.to_le_bytes());
    }
    put(b"data");
    put(&(count * 4).to_le_bytes());
    for _ in 0..count * 2 {
        put(&level.to_le_bytes());
    }
    let path = folder.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("timbre-core-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[derive(Default)]
struct Seen {
    counted: Vec<String>,
    asked: Vec<(String, u64)>,
    positions: BTreeMap<String, Option<f64>>,
    tuned_in: usize,
}
#[derive(Clone, Default)]
struct Pretend {
    files: Arc<HashMap<String, PathBuf>>,
    /// Songs that are live streams: how often their three pieces come, and what happens then
    live: Arc<Mutex<HashMap<String, (usize, std::result::Result<(), playback_engine::Error>)>>>,
    runtime: Option<tokio::runtime::Handle>,
    seen: Arc<Mutex<Seen>>,
}
impl Around for Pretend {
    fn load(&self, song: &Song) -> std::result::Result<Arc<Load>, Trouble> {
        if let Some((times, then)) = self.live.lock().unwrap().get(&song.id) {
            self.seen.lock().unwrap().tuned_in += 1;
            let pieces = [&include_bytes!("live/1.mp4")[..], include_bytes!("live/2.mp4"), include_bytes!("live/3.mp4")];
            let all = pieces.iter().cycle().take(times * 3).map(|piece| piece.to_vec()).collect();
            return Ok(Load::pretend(self.runtime.as_ref().unwrap(), all, then.clone()));
        }
        Load::local(self.files.get(&song.id).ok_or(Trouble { text: "gone".into(), refused: true })?)
    }
    fn look_for_similar(&self, song: Arc<Song>, turn: u64) {
        self.seen.lock().unwrap().asked.push((song.id.clone(), turn));
    }
    fn count(&self, song: &Song) {
        self.seen.lock().unwrap().counted.push(song.id.clone());
    }
    fn keep_position(&self, song: &Song, position: Option<f64>) {
        self.seen.lock().unwrap().positions.insert(song.id.clone(), position);
    }
}

struct Desk {
    player: Arc<Player>,
    out: Arc<Output>,
    seen: Arc<Mutex<Seen>>,
}

/// Songs "a", "b", "c" … of these lengths, at levels 0.1, 0.2, 0.3 …
fn desk(name: &str, lengths: &[f64]) -> (Desk, Vec<Song>) {
    let folder = folder(name);
    let ids: Vec<String> = (0..lengths.len()).map(|n| char::from(b'a' + n as u8).to_string()).collect();
    let files = ids.iter().zip(lengths).enumerate().map(|(n, (id, length))| (id.clone(), tone(&folder, id, *length, 3277 * (n as i16 + 1)))).collect();
    let around = Pretend { files: Arc::new(files), ..Pretend::default() };
    let (out, seen) = (Output::new(RATE), around.seen.clone());
    let songs = ids.iter().zip(lengths).map(|(id, length)| Song { id: id.clone(), title: id.to_uppercase(), kind: Kind::Local, duration: *length, ..Song::default() }).collect();
    let player = Player::new(Box::new(around), out.clone());
    player.choose(None, None, Some(false));
    (Desk { player, out, seen }, songs)
}

impl Desk {
    /// Listens for so many seconds, faster than real time, and writes down which songs were heard for how long
    fn listen(&self, seconds: f64) -> Vec<(char, f64)> {
        let mut heard: Vec<(char, usize)> = Vec::new();
        let mut piece = [0f32; 160]; // a hundredth of a second
        for _ in 0..(seconds * 100.0).round() as usize {
            // The decoder works beside this, so give it the moment it would have
            for _ in 0..200 {
                self.player.tick();
                let ready = self.out.now().is_none_or(|look| look.ahead >= 0.01 || look.over || look.trouble.is_some());
                if ready {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            self.out.fill(&mut piece);
            for frame in piece.chunks(2) {
                let level = (frame[0] * 10.0).round() as u8;
                let song = if level == 0 { '-' } else { char::from(b'a' + level - 1) };
                match heard.last_mut() {
                    Some((last, count)) if *last == song => *count += 1,
                    _ => heard.push((song, 1)),
                }
            }
        }
        heard.into_iter().map(|(song, count)| (song, count as f64 / f64::from(RATE))).collect()
    }
}

#[test]
fn songs_follow_each_other_without_a_gap() {
    let (desk, songs) = desk("gapless", &[2.0, 1.5, 1.0]);
    desk.player.play(songs, 0);
    assert_eq!(desk.listen(5.0), [('a', 2.0), ('b', 1.5), ('c', 1.0), ('-', 0.5)]);
    assert!(!desk.player.status().playing, "stops at the end of the queue");
    assert_eq!(desk.seen.lock().unwrap().counted, ["a", "b", "c"], "each counted once, at its half");
}

/// A phone doesn't wait for the decoder: a song that comes too slowly has gaps, but nothing is lost
#[test]
fn a_slow_decoder_makes_gaps_and_loses_nothing() {
    let (desk, songs) = desk("slow", &[1.0, 1.0]);
    desk.player.play(songs, 0);
    let (mut heard, mut piece) = ([0; 3], [0f32; 160]);
    for turn in 0..3000 {
        if turn % 7 == 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
        desk.player.tick();
        desk.out.fill(&mut piece);
        for frame in piece.chunks(2) {
            heard[(frame[0] * 10.0).round() as usize] += 1;
        }
    }
    assert_eq!(heard[1..], [RATE, RATE]);
}

#[test]
fn next_previous_and_jumping() {
    let (desk, songs) = desk("buttons", &[20.0, 20.0, 20.0]);
    desk.player.play(songs, 1);
    assert_eq!(desk.listen(1.0), [('b', 1.0)]);
    desk.player.next();
    assert_eq!(desk.listen(1.0), [('c', 1.0)]);
    desk.player.previous();
    assert_eq!((desk.listen(4.0), desk.player.status().at), (vec![('b', 4.0)], 1));
    desk.player.previous();
    let status = desk.player.status();
    assert_eq!((status.at, status.elapsed), (1, 0.0), "after three seconds it goes back to the start");
    desk.player.seek(19.0);
    assert_eq!(desk.player.status().elapsed, 19.0);
    assert_eq!(desk.listen(2.0), [('b', 1.0), ('c', 1.0)], "the jump lands on the second");
    desk.player.pause(true);
    assert_eq!(desk.listen(1.0), [('-', 1.0)]);
    desk.player.toggle();
    assert_eq!((desk.listen(1.0), desk.player.status().elapsed), (vec![('c', 1.0)], 2.0));
}

#[test]
fn a_change_of_the_queue_changes_what_follows() {
    let (desk, songs) = desk("queue", &[2.0, 1.0, 1.0]);
    desk.player.play(songs[..2].to_vec(), 0);
    desk.listen(1.0);
    desk.player.play_next(songs[2].clone());
    assert_eq!(desk.listen(3.0), [('a', 1.0), ('c', 1.0), ('b', 1.0)]);
    desk.player.play(songs.clone(), 0);
    desk.listen(1.0);
    desk.player.remove(1);
    assert_eq!(desk.listen(2.0), [('a', 1.0), ('c', 1.0)]);
}

#[test]
fn repeats_one_song_or_all() {
    let (desk, songs) = desk("repeat", &[1.0, 1.0]);
    desk.player.choose(None, Some(Repeat::One), None);
    desk.player.play(songs, 0);
    assert_eq!(desk.listen(2.5), [('a', 2.5)]);
    assert_eq!(desk.seen.lock().unwrap().counted, ["a", "a"], "counted each time, the third is not at its half");
    desk.player.choose(None, Some(Repeat::All), None);
    assert_eq!(desk.listen(2.0), [('a', 0.5), ('b', 1.0), ('a', 0.5)]);
    desk.player.choose(None, Some(Repeat::One), None);
    desk.player.next();
    assert_eq!(desk.listen(0.5), [('b', 0.5)], "Next still goes on");
}

#[test]
fn a_song_that_does_not_play_is_skipped_only_when_it_came_by_itself() {
    let (desk, mut songs) = desk("skip", &[1.0, 1.0, 1.0]);
    songs[1].id = "missing".into();
    desk.player.play(songs.clone(), 0);
    let heard: Vec<char> = desk.listen(2.5).into_iter().map(|h| h.0).collect();
    assert_eq!(heard, ['a', 'c', '-']);
    assert_eq!(desk.player.status().messages, ["Skipped B. Gone."]);
    desk.player.play_at(1);
    desk.listen(0.5);
    let status = desk.player.status();
    assert_eq!((status.playing, status.at), (false, 1));
    assert_eq!(status.messages, ["B could not play. Gone. Choose another song."]);
}

/// "a" is a file of 25 seconds and "b" a live stream
fn desk_with_live(name: &str, times: usize, then: std::result::Result<(), playback_engine::Error>) -> (Desk, Vec<Song>, tokio::runtime::Runtime) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let path = tone(&folder(name), "a", 25.0, 3277);
    let around = Pretend { files: Arc::new([("a".into(), path)].into()), live: Arc::new(Mutex::new([("b".into(), (times, then))].into())), runtime: Some(runtime.handle().clone()), ..Pretend::default() };
    let (out, seen) = (Output::new(RATE), around.seen.clone());
    let songs = ["a", "b"].map(|id| Song { id: id.into(), title: id.to_uppercase(), kind: Kind::Youtube, ..Song::default() }).to_vec();
    let player = Player::new(Box::new(around), out.clone());
    player.choose(None, None, Some(false));
    (Desk { player, out, seen }, songs, runtime)
}

impl Desk {
    /// Seconds that were loud, and seconds that were silent, in pieces of 20 ms
    fn loudness(&self, seconds: f64) -> (f64, f64) {
        let mut piece = [0f32; 320];
        let (mut loud, mut quiet) = (0, 0);
        for _ in 0..(seconds * 50.0) as usize {
            for _ in 0..500 {
                self.player.tick();
                if self.out.now().is_none_or(|look| look.ahead >= 0.02 || look.over || look.trouble.is_some()) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            self.out.fill(&mut piece);
            let power = (piece.iter().map(|sample| sample * sample).sum::<f32>() / 320.0).sqrt();
            if power > 0.07 { loud += 1 } else { quiet += 1 }
        }
        (f64::from(loud) / 50.0, f64::from(quiet) / 50.0)
    }
}

#[test]
fn a_live_stream_plays_without_gaps_and_ends_when_the_broadcast_is_over() {
    let (desk, songs, _runtime) = desk_with_live("live", 6, Ok(()));
    desk.player.play(songs[1..].to_vec(), 0);
    let (loud, quiet) = desk.loudness(31.0);
    assert!(loud > 30.8 && quiet < 0.2, "pieces are joined without a hole: {loud} {quiet}");
    let status = desk.player.status();
    assert!(status.playing && status.duration == 0.0 && status.elapsed > 30.0, "{status:?}");
    assert_eq!(desk.seen.lock().unwrap().counted, ["b"]);
    desk.loudness(7.0);
    assert!(!desk.player.status().playing, "over");
    assert_eq!(desk.seen.lock().unwrap().tuned_in, 1);
}

#[test]
fn a_live_stream_has_no_place_to_jump_to() {
    let (desk, songs, _runtime) = desk_with_live("livejump", 100, Ok(()));
    desk.player.play(songs, 1);
    desk.loudness(5.0);
    desk.player.seek(60.0);
    let (loud, _) = desk.loudness(2.0);
    assert!(loud > 1.9);
    assert_eq!((desk.player.status().elapsed.round(), desk.seen.lock().unwrap().tuned_in), (7.0, 1), "the bar does nothing");
    desk.player.pause(true);
    desk.player.pause(false);
    assert_eq!(desk.seen.lock().unwrap().tuned_in, 1, "a short pause goes on where it was");
    desk.player.previous();
    assert_eq!(desk.player.status().at, 0, "Previous goes to the song before, not to a beginning");
}

#[test]
fn a_live_stream_is_not_fetched_before_its_turn() {
    let (desk, songs, _runtime) = desk_with_live("livenext", 100, Ok(()));
    desk.player.play(songs, 0);
    for _ in 0..200 {
        desk.loudness(0.1);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(desk.out.next().is_none(), "what waits would be out of date");
    desk.loudness(8.0);
    let status = desk.player.status();
    assert!(status.playing && status.at == 1 && status.elapsed > 1.0, "{status:?}");
    assert_eq!(desk.seen.lock().unwrap().tuned_in, 2, "a look ahead, and then for real");
}

#[test]
fn a_live_stream_that_breaks_off_is_tried_again_and_then_says_why() {
    let (desk, songs, _runtime) = desk_with_live("livebreaks", 0, Err(playback_engine::Error::BrokeOff));
    desk.player.play(songs[1..].to_vec(), 0);
    let mut messages = Vec::new();
    for _ in 0..400 {
        desk.loudness(0.02);
        std::thread::sleep(Duration::from_millis(10));
        messages.extend(desk.player.status().messages);
    }
    assert_eq!(messages, ["B could not play. The audio broke off. Tap Reload song in Now Playing, or choose another song."]);
    assert_eq!(desk.seen.lock().unwrap().tuned_in, 3);
}

#[test]
fn autoplay_adds_similar_songs_and_waits_for_them_at_the_end() {
    let (desk, songs) = desk("autoplay", &[1.0, 1.0]);
    desk.player.choose(None, None, Some(true));
    desk.player.play(songs[..1].to_vec(), 0);
    assert_eq!(desk.listen(1.5), [('a', 1.0), ('-', 0.5)]);
    let status = desk.player.status();
    assert!(status.playing && status.loading, "it still wants to play");
    let turn = {
        let seen = desk.seen.lock().unwrap();
        assert_eq!(seen.asked.len(), 1, "asked once: {:?}", seen.asked);
        seen.asked[0].1
    };
    desk.player.found_similar(turn, Ok(vec![songs[0].clone(), songs[1].clone()]));
    assert_eq!((desk.listen(1.0), desk.player.queue().1.len()), (vec![('b', 1.0)], 2), "the song that is there already isn't added");
}

#[test]
fn shuffle_plays_every_song_once() {
    let (desk, songs) = desk("shuffle", &[0.5; 6]);
    desk.player.choose(Some(true), None, None);
    desk.player.play(songs, 2);
    let heard = desk.listen(3.5);
    let mut order: Vec<char> = heard.iter().map(|h| h.0).collect();
    assert_eq!((order[0], order.pop()), ('c', Some('-')));
    order.sort_unstable();
    assert_eq!(order, ['a', 'b', 'c', 'd', 'e', 'f']);
}

#[test]
fn chapters_keep_their_place_and_their_ends() {
    let (desk, songs) = desk("chapters", &[10.0]);
    let part = |n: u32, start_time: f64, end_time: f64| Song { id: "a".into(), title: format!("Chapter {n}"), book: true, start_time, end_time, duration: end_time - start_time, ..songs[0].clone() };
    let chapters = vec![part(1, 0.0, 4.0), part(2, 4.0, 10.0)];
    desk.player.restore(chapters.clone(), 1, &Playing::default(), [("a".to_string(), 7.0)].into());
    assert_eq!(desk.player.status().elapsed, 3.0, "shows where it will go on");
    desk.player.pause(false);
    assert_eq!(desk.listen(1.0), [('a', 1.0)]);
    let status = desk.player.status();
    assert_eq!((status.elapsed, status.duration), (4.0, 6.0));
    assert!(desk.seen.lock().unwrap().positions["a"].is_some_and(|at| at > 6.9));
    desk.listen(3.0);
    assert_eq!((desk.player.status().playing, desk.seen.lock().unwrap().positions["a"]), (false, None), "finished ones start over");
}

#[test]
fn the_sleep_timer_stops_the_music_even_between_songs() {
    let (desk, songs) = desk("sleep", &[1.0, 1.0]);
    desk.player.play(songs, 0);
    desk.listen(0.5);
    desk.player.sleep(Sleep::AtEnd);
    assert_eq!(desk.listen(1.0), [('a', 0.5), ('-', 0.5)]);
    assert_eq!(desk.player.status().sleep, Sleep::Off);
    desk.player.toggle();
    assert_eq!(desk.listen(0.5), [('b', 0.5)], "Play goes on with the next song");
    desk.player.sleep(Sleep::In { left: 0.03, minutes: 1 });
    desk.listen(0.05);
    std::thread::sleep(Duration::from_millis(40));
    desk.listen(0.05);
    let status = desk.player.status();
    assert_eq!((status.playing, status.sleep, status.messages), (false, Sleep::Off, vec!["Sleep timer — paused".to_string()]));
}

#[test]
fn the_library_is_kept_with_what_the_screens_do_not_know() {
    let home = folder("library");
    let copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../library/tests/today");
    let core = Core::with(&home, &home, RATE).unwrap();
    let report = core.take_over(&copy).unwrap();
    assert!(report.contains("would change: 0"), "{report}");
    let whole = |core: &Core| core.tell("library", "null").unwrap();
    let before = whole(&core);
    assert!(before["library"].as_array().is_some_and(|songs| !songs.is_empty()));
    // The screens hand back less than they were given
    let lean = |songs: &Value| -> Vec<Value> { songs.as_array().unwrap().iter().map(|s| json!({ "id": s["id"], "kind": s["kind"], "title": s["title"] })).collect() };
    let lists: Vec<Value> = before["playlists"].as_array().unwrap().iter().map(|p| json!({ "id": p["id"], "name": p["name"], "tracks": lean(&p["tracks"]) })).collect();
    core.tell("save", &json!({ "favourites": lean(&before["favourites"]), "playlists": lists }).to_string()).unwrap();
    let after = whole(&core);
    let different: Vec<&String> = before.as_object().unwrap().keys().filter(|key| before[*key] != after[*key]).collect();
    assert!(different.is_empty(), "lost on the way: {different:?}");
    core.tell("save", r#"{"theme":"Paper","searchHistory":["new"],"navModel":"Top bar","discordHideBooks":false}"#).unwrap();
    core.save();
    let again = Core::with(&home, &home, RATE).unwrap();
    let after = whole(&again);
    assert_eq!((&after["choices"]["theme"], &after["searchHistory"], &after["library"]), (&json!("Paper"), &json!(["new"]), &before["library"]));
    assert_eq!((&after["choices"]["navModel"], &after["choices"]["discordHideBooks"]), (&json!("Top bar"), &json!(false)));
    assert_eq!(again.player.queue().1.len(), core.player.queue().1.len());
}

#[test]
fn a_copy_of_the_library_can_be_taken_over_again() {
    let home = folder("copy");
    let core = Core::with(&home, &home, RATE).unwrap();
    core.take_over(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../library/tests/today")).unwrap();
    core.tell("save", r#"{"theme":"Paper"}"#).unwrap(); // not written to a file yet
    core.copy_library(std::fs::File::create(home.join("copy.zip")).unwrap()).unwrap();
    let there = home.join("unpacked");
    let unzip = std::process::Command::new("unzip").arg("-q").arg(home.join("copy.zip")).arg("-d").arg(&there).status().unwrap();
    assert!(unzip.success());
    let other = folder("copied");
    let new = Core::with(&other, &other, RATE).unwrap();
    new.take_over(&there).unwrap();
    let whole = |core: &Core| core.tell("library", "null").unwrap();
    assert_eq!(whole(&new), whole(&core));
    assert_eq!(whole(&new)["choices"]["theme"], "Paper");
    assert!(!whole(&new)["library"].as_array().unwrap().is_empty());
}

#[test]
fn a_download_is_found_again_and_can_be_deleted() {
    let home = folder("downloads");
    let core = Core::with(&home, &home, RATE).unwrap();
    let file = tone(&home.join("audio"), "download-dQw4w9WgXcQ.webm", 1.0, 3277);
    let song = Song { id: "local:1".into(), kind: Kind::Local, title: "Saved".into(), downloaded: true, source_id: "dQw4w9WgXcQ".into(), ..Song::default() };
    core.store.add_download(song, file.clone());
    core.tell("download", r#"{"id":"dQw4w9WgXcQ"}"#).unwrap();
    let state = core.tell("state", "null").unwrap();
    assert_eq!((&state["library"], &state["messages"], &state["jobs"]), (&json!(1), &json!(["Already downloaded"]), &json!([])));
    core.save();
    let again = Core::with(&home, &home, RATE).unwrap();
    assert_eq!(again.store.path("local:1"), Some(file.clone()));
    again.tell("enqueue", r#"{"id":"local:1","kind":"local"}"#).unwrap();
    again.tell("deleteDownload", r#""local:1""#).unwrap();
    assert!(!file.exists() && again.player.queue().1.is_empty());
    assert_eq!(again.tell("library", "null").unwrap()["library"], json!([]));
    assert!(again.tell("deleteDownload", r#""local:1""#).is_err());
}

#[test]
fn music_comes_in_and_goes_out() {
    let home = folder("in-and-out");
    let core = Core::with(&home, &home.join("scratch"), RATE).unwrap();
    std::fs::create_dir_all(home.join("scratch")).unwrap();
    let file = tone(&home, "Song of the user.wav", 2.0, 3277);
    let bytes = std::fs::read(&file).unwrap();
    assert_eq!(core.import(std::fs::File::open(&file).unwrap(), "Song of the user.wav", false), Ok(1));
    assert!(core.import(std::fs::File::open(&file).unwrap(), "letter.txt", false).is_err());
    let library = core.tell("library", "null").unwrap();
    let song: Song = serde_json::from_value(library["library"][0].clone()).unwrap();
    assert_eq!((song.title.as_str(), song.duration.round()), ("Song of the user", 2.0));
    assert!(library["files"][&song.id].as_str().unwrap().ends_with(".wav"));
    assert!(!core.busy());

    // As it is, as an MP3 file, and in a ZIP file
    let out = |name: &str| std::fs::File::create(home.join(name)).unwrap();
    assert_eq!(core.export_name(song.clone(), "MP3 320").unwrap(), "Song of the user.mp3");
    core.export_song(out("same"), song.clone(), "Original").unwrap();
    assert_eq!(std::fs::read(home.join("same")).unwrap(), bytes);
    core.export_song(out("mp3"), song.clone(), "MP3 320").unwrap();
    assert!(std::fs::read(home.join("mp3")).unwrap().starts_with(b"ID3"));
    core.export_library(out("zip"), &[song.id.clone()], "Original").unwrap();
    let zip = std::fs::read(home.join("zip")).unwrap();
    assert!(zip.starts_with(b"PK") && zip.len() > bytes.len());
    assert!(core.export_song(out("other"), song.clone(), "WAV").is_err());
    assert_eq!(core.state(None)["export"], Value::Null);

    core.save();
    let again = Core::with(&home, &home.join("scratch"), RATE).unwrap();
    assert!(again.store.path(&song.id).unwrap().exists());
}

#[test]
fn a_song_that_was_heard_stays_for_playing_offline() {
    let home = folder("offline");
    let core = Core::with(&home, &home, RATE).unwrap();
    let file = tone(&home, "heard.wav", 8.0, 3277);
    let load = Load::local(&file).unwrap();
    let kept = core.runtime.block_on(core.cache.keep(&files::Played(load), "dQw4w9WgXcQ")).unwrap();
    assert_eq!(std::fs::read(kept).unwrap(), std::fs::read(&file).unwrap());
    let size = std::fs::metadata(&file).unwrap().len();
    assert_eq!(core.ask("cache", "null").unwrap(), json!([size, 1]));
    // It plays without YouTube
    core.tell("play", r#"{"songs":[{"id":"dQw4w9WgXcQ","kind":"youtube","title":"Heard"}],"at":0}"#).unwrap();
    let load = core.out.song().unwrap();
    assert!(load.load().whole());
    core.tell("clearCache", "null").unwrap();
    assert_eq!(core.ask("cache", "null").unwrap(), json!([0, 0]));
}

#[test]
fn a_download_whose_file_is_gone_can_be_downloaded_again() {
    let home = folder("again");
    let core = Core::with(&home, &home, RATE).unwrap();
    let song = |id: &str| Song { id: id.into(), kind: Kind::Local, downloaded: true, source_id: "dQw4w9WgXcQ".into(), ..Song::default() };
    core.store.add_download(song("local:old"), home.join("gone.webm"));
    core.tell("save", r#"{"favourites":[{"id":"local:old","kind":"local"}]}"#).unwrap();
    assert!(!core.store.is_downloaded("dQw4w9WgXcQ"));
    let file = tone(&home, "new.wav", 1.0, 3277);
    core.store.add_download(song("local:new"), file.clone());
    assert_eq!(core.store.download_of("dQw4w9WgXcQ"), Some(file));
    let library = core.tell("library", "null").unwrap();
    assert_eq!((library["library"].as_array().unwrap().len(), &library["favourites"][0]["id"]), (1, &json!("local:new")));
}

#[test]
fn the_lastfm_keys_stay_out_of_the_screens() {
    let home = folder("lastfm");
    let core = Core::with(&home, &home, RATE).unwrap();
    core.scrobbling.set(Some(r#"{"apiKey":"k1","apiSecret":"s1","session":"t1","username":"Ada"}"#)).unwrap();
    assert_eq!(core.state(None)["lastfm"], json!({ "name": "Ada", "pending": false, "error": "" }));
    assert!(core.scrobbling.set(Some("{")).is_err());
    core.scrobbling.set(None).unwrap();
    assert_eq!(core.state(None)["lastfm"]["name"], Value::Null);
}

#[test]
fn the_screens_get_the_queue_only_when_it_changed() {
    let home = folder("state");
    let core = Core::with(&home, &home, RATE).unwrap();
    core.tell("enqueue", r#"{"id":"dQw4w9WgXcQ","title":"Song"}"#).unwrap();
    let state = core.tell("state", "null").unwrap();
    assert_eq!(state["queue"]["songs"][0]["title"], "Song");
    let same = core.tell("state", &state["version"].to_string()).unwrap();
    assert_eq!((same["queue"].is_null(), &same["playing"]), (true, &json!(false)));
    assert!(core.tell("nonsense", "null").is_err() && core.tell("play", "{}").is_err() && core.ask("nonsense", "null").is_err());
}

#[test]
fn todays_library_is_put_aside_before_the_first_change() {
    let folder = folder("aside");
    let old = r#"{"library":[],"playlists":[{"id":"p","name":"Mine","ids":[]}]}"#;
    std::fs::write(folder.join("library.json"), old).unwrap();
    for text in ["first", "second"] {
        drop(store::Store::open(&folder).unwrap());
        assert_eq!(std::fs::read_to_string(folder.join("before-rust/library.json")).unwrap(), old, "{text} start");
        std::fs::write(folder.join("library.json"), r#"{"library":[]}"#).unwrap();
    }
}

#[test]
fn songs_that_autoplay_saved_belong_to_one_artist() {
    let folder = folder("bylines");
    let library = json!({
        "library": [{ "id": "d", "kind": "local", "sourceId": "abcdefghijk", "title": "D", "artist": "Queen • 5 views" }, { "id": "own", "kind": "local", "title": "O", "artist": "Queen • 5 views" }],
        "favourites": [{ "id": "aaaaaaaaaaa", "kind": "youtube", "title": "A", "artist": "Queen • 2.1B views • 14M likes" }],
        "timbre": { "artistMetadata": { "Queen • 2.1B views • 14M likes": { "artwork": "photo" } } },
    });
    std::fs::write(folder.join("library.json"), library.to_string()).unwrap();
    let whole = crate::store::Store::open(&folder).unwrap().whole().unwrap();
    assert_eq!(whole["library"][0]["artist"], "Queen");
    assert_eq!(whole["library"][1]["artist"], "Queen • 5 views", "a file's own name stays");
    assert_eq!((&whole["favourites"][0]["artist"], &whole["favourites"][0]["byline"]), (&json!("Queen"), &json!("Queen • 2.1B views • 14M likes")));
    assert_eq!(whole["choices"]["artistMetadata"]["Queen"]["artwork"], "photo");
}

#[test]
fn an_artists_photo_adds_to_what_was_known() {
    let folder = folder("faces");
    std::fs::write(folder.join("library.json"), r#"{"library":[],"timbre":{"artistMetadata":{"A":{"artistId":"UC1","artwork":"old"},"B":{"artwork":"b"}}}}"#).unwrap();
    let store = store::Store::open(&folder).unwrap();
    store.save(serde_json::from_value(json!({ "artistMetadata": { "A": { "artwork": "new" }, "C": { "artwork": "c" } } })).unwrap());
    assert_eq!(store.whole().unwrap()["choices"]["artistMetadata"], json!({ "A": { "artistId": "UC1", "artwork": "new" }, "B": { "artwork": "b" }, "C": { "artwork": "c" } }));
}

#[test]
fn a_message_reaches_the_screens_whoever_else_looks_at_the_player() {
    let (desk, songs) = desk("messages", &[1.0]);
    desk.player.play(vec![Song { id: "gone".into(), ..songs[0].clone() }], 0);
    desk.player.glance();
    desk.player.previous();
    assert_eq!(desk.player.status().messages.len(), 1);
    assert!(desk.player.status().messages.is_empty(), "said once");
}

#[test]
fn autoplay_gives_up_with_a_reason() {
    let (desk, songs) = desk("give-up", &[1.0]);
    desk.player.choose(None, None, Some(true));
    desk.player.play(songs.clone(), 0);
    desk.listen(1.5);
    let turn = desk.seen.lock().unwrap().asked[0].1;
    for _ in 0..3 {
        assert!(desk.player.status().playing);
        desk.player.found_similar(turn, Err("no connection".into()));
    }
    let status = desk.player.status();
    assert_eq!((status.playing, status.loading, status.messages), (false, false, vec!["Autoplay: no connection".to_string()]));
}

#[test]
fn a_finished_chapter_is_remembered_as_heard_and_starts_over() {
    let home = folder("heard");
    let file = tone(&home, "book.wav", 10.0, 3277);
    let core = Core::with(&home, &home, RATE).unwrap();
    let chapter = |n: u32, start_time: f64, end_time: f64| Song { id: format!("local:b:chapter:{n}"), kind: Kind::Local, book: true, start_time, end_time, duration: end_time - start_time, ..Song::default() };
    let chapters = vec![chapter(0, 0.0, 4.0), chapter(1, 4.0, 10.0)];
    core.store.add(chapters.clone(), chapters.iter().map(|c| (c.id.clone(), file.to_string_lossy().into_owned())).collect());
    let around = core.player.clone();
    around.play(chapters.clone(), 0);
    let mut piece = [0f32; 1600];
    for _ in 0..600 {
        core.player.tick();
        std::thread::sleep(Duration::from_millis(1));
        core.out.fill(&mut piece);
        if core.player.glance().at == 1 {
            break;
        }
    }
    core.save();
    let again = Core::with(&home, &home, RATE).unwrap();
    assert_eq!(again.tell("library", "null").unwrap()["choices"]["positions"]["local:b:chapter:0"], 4.0);
    again.player.play_at(0);
    again.player.tick();
    assert!(again.player.glance().elapsed < 0.1, "from its start: {}", again.player.glance().elapsed);
}

#[test]
fn a_library_that_can_not_be_saved_is_mentioned_once() {
    let home = folder("full");
    let core = Core::with(&home, &home, RATE).unwrap();
    std::fs::create_dir_all(home.join("library.json.new")).unwrap(); // in the way
    core.save();
    core.save();
    let messages = |core: &Core| core.tell("state", "null").unwrap()["messages"].as_array().unwrap().len();
    assert_eq!((messages(&core), messages(&core)), (1, 0));
    core.save();
    assert_eq!(messages(&core), 0, "not again while it goes on");
    std::fs::remove_dir(home.join("library.json.new")).unwrap();
    core.save();
    assert!(home.join("library.json").exists());
}

#[test]
fn play_begins_again_when_nothing_follows() {
    let (desk, songs) = desk("again", &[1.0, 1.0]);
    desk.player.play(songs, 1);
    assert_eq!(desk.listen(1.5), [('b', 1.0), ('-', 0.5)]);
    desk.player.toggle();
    assert_eq!(desk.listen(0.5), [('b', 0.5)]);
    desk.player.next();
    assert!(!desk.player.status().playing, "nothing follows");
    desk.player.toggle();
    assert_eq!(desk.listen(1.0), [('b', 0.5), ('-', 0.5)], "it goes on where it stopped");
}

#[test]
fn a_late_answer_does_not_reach_another_queue() {
    let (desk, songs) = desk("late", &[1.0, 1.0, 1.0]);
    desk.player.choose(None, None, Some(true));
    desk.player.play(songs[..1].to_vec(), 0);
    desk.listen(0.5);
    desk.player.play(songs[1..2].to_vec(), 0);
    desk.listen(0.5);
    let asked = desk.seen.lock().unwrap().asked.clone();
    assert_eq!(asked.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    desk.player.found_similar(asked[0].1, Ok(vec![songs[2].clone()]));
    assert_eq!(desk.player.queue().1.len(), 1);
    desk.player.found_similar(asked[1].1, Ok(vec![songs[2].clone()]));
    assert_eq!(desk.player.queue().1.len(), 2);
}

#[test]
fn another_library_leaves_nothing_of_the_queue_before() {
    let (desk, songs) = desk("restored", &[1.0, 1.0, 1.0]);
    desk.player.play(songs.clone(), 1);
    desk.listen(0.5); // it knows by now that the third follows
    desk.player.pause(true);
    desk.out.clear();
    desk.player.restore(songs[..1].to_vec(), 0, &Playing { volume: 1.0, autoplay: false, ..Playing::default() }, BTreeMap::new());
    desk.player.next();
    desk.player.toggle();
    assert_eq!(desk.listen(1.5), [('a', 1.0), ('-', 0.5)]);
}

#[test]
fn going_back_while_waiting_for_similar_songs_plays_at_once() {
    let (desk, songs) = desk("back", &[1.0]);
    desk.player.choose(None, None, Some(true));
    desk.player.play(songs, 0);
    desk.listen(1.5);
    assert!(desk.player.status().loading);
    desk.player.seek(0.5);
    assert_eq!(desk.listen(0.4), [('a', 0.4)]);
    assert!(!desk.player.status().loading);
}

#[test]
fn a_library_that_can_not_be_taken_over_leaves_the_old_one() {
    let home = folder("refused");
    let core = Core::with(&home, &home, RATE).unwrap();
    core.tell("save", r#"{"theme":"Paper"}"#).unwrap();
    core.save();
    let before = std::fs::read(home.join("library.json")).unwrap();
    std::fs::create_dir_all(home.join("downloads.json/in the way")).unwrap(); // the last of the three
    let copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../library/tests/today");
    assert!(core.take_over(&copy).is_err());
    assert_eq!(std::fs::read(home.join("library.json")).unwrap(), before);
    assert_eq!(core.tell("library", "null").unwrap()["choices"]["theme"], "Paper");
    std::fs::remove_dir_all(home.join("downloads.json")).unwrap();
    core.take_over(&copy).unwrap();
    assert_eq!(std::fs::read(home.join("before-library.json")).unwrap(), before);
    let queue = || core.player.queue().1.len();
    let taken = queue();
    core.save();
    let again = Core::with(&home, &home, RATE).unwrap();
    assert_eq!((again.player.queue().1.len(), queue()), (taken, taken));
}

#[test]
fn where_the_files_are_is_written_later_when_it_fails_at_first() {
    let home = folder("files-later");
    let core = Core::with(&home, &home, RATE).unwrap();
    std::fs::create_dir_all(home.join("files.json.new")).unwrap(); // in the way
    core.store.add(vec![Song { id: "own".into(), ..Song::default() }], [("own".to_string(), "/song".to_string())].into());
    core.save();
    assert_eq!(core.tell("state", "null").unwrap()["messages"].as_array().unwrap().len(), 1);
    std::fs::remove_dir(home.join("files.json.new")).unwrap();
    core.save();
    let written: Value = serde_json::from_slice(&std::fs::read(home.join("files.json")).unwrap()).unwrap();
    assert_eq!(written["own"], "/song");
}

#[test]
fn files_stay_in_their_folders_and_keep_their_place_in_lists() {
    let home = folder("own-files");
    std::fs::create_dir_all(home.join("music")).unwrap();
    let core = Core::with(&home.join("library"), &home.join("scratch"), RATE).unwrap();
    let paths = ["One.wav", "Two.wav", "letter.txt"].map(|name| tone(&home.join("music"), name, 1.0, 3277));
    let mut asked = Vec::new();
    let added = core.add_files(&paths, false, "/cover/", |at| { asked.push(at); true }).unwrap();
    assert_eq!((added.songs.len(), added.lost, asked), (2, 1, vec![0, 1, 2]));
    assert!(std::fs::read_dir(home.join("library/audio")).unwrap().next().is_none(), "nothing is copied");
    let [one, two] = [&added.songs[0], &added.songs[1]];
    assert_eq!((one.title.as_str(), core.place(&one.id)), ("One", Some(paths[0].clone())));

    core.tell("save", &json!({ "favourites": [one], "playlists": [{ "id": "p", "name": "P", "tracks": [two, one] }] }).to_string()).unwrap();
    core.tell("play", &json!({ "songs": [one, two], "at": 0 }).to_string()).unwrap();
    // Again, longer: the same song, everywhere
    tone(&home.join("music"), "One.wav", 2.0, 3277);
    let again = core.add_files(&paths[..1], false, "/cover/", |_| true).unwrap();
    assert_eq!((&again.songs[0].id, core.own_files().len()), (&one.id, 2));
    let library = core.tell("library", "null").unwrap();
    for place in ["/library/0", "/favourites/0", "/playlists/0/tracks/1"] {
        let song = library.pointer(place).unwrap();
        assert_eq!((song["duration"].as_f64().map(f64::round), &song["added"]), (Some(2.0), &json!(one.added)), "{place}");
    }
    assert_eq!(core.player.queue().1[0].duration.round(), 2.0);

    core.files_moved(&[(paths[0].clone(), home.join("music/Else.wav"))]);
    assert_eq!(core.place(&one.id), Some(home.join("music/Else.wav")));

    // The other copy takes its place, once in each list
    core.remove_songs(&[one.id.clone()].into(), Some(&two.id));
    let library = core.tell("library", "null").unwrap();
    let ids = |list: &Value| -> Vec<String> { list.as_array().unwrap().iter().map(|song| song["id"].as_str().unwrap().into()).collect() };
    let only = vec![two.id.clone()];
    assert_eq!([&library["library"], &library["favourites"], &library["playlists"][0]["tracks"]].map(ids), [only.clone(), only.clone(), only]);
    assert_eq!((core.player.queue().1.len(), core.place(&one.id)), (1, None));
}

#[test]
fn a_cancelled_import_keeps_what_it_has() {
    let home = folder("own-cancelled");
    std::fs::create_dir_all(home.join("music")).unwrap();
    let core = Core::with(&home.join("library"), &home.join("scratch"), RATE).unwrap();
    let paths = ["One.wav", "Two.wav"].map(|name| tone(&home.join("music"), name, 1.0, 3277));
    assert_eq!(core.add_files(&paths, false, "", |at| at < 1).unwrap().songs.len(), 1);
}

#[test]
fn what_is_no_longer_in_a_file_leaves_the_library() {
    let home = folder("own-less");
    std::fs::create_dir_all(home.join("music")).unwrap();
    let core = Core::with(&home.join("library"), &home.join("scratch"), RATE).unwrap();
    let path = tone(&home.join("music"), "Book.wav", 1.0, 3277);
    let id = core.add_files(std::slice::from_ref(&path), false, "", |_| true).unwrap().songs[0].id.clone();
    // As if it had been read when it still had chapters
    let chapter = |at: usize| Song { id: format!("{id}:chapter:{at}"), kind: Kind::Local, title: format!("Chapter {at}"), book: true, ..Song::default() };
    core.merge(&[chapter(0), chapter(1)], (0..2).map(|at| (chapter(at).id, path.to_str().unwrap().to_string())).collect());
    assert_eq!(core.own_files().len(), 3);
    core.add_files(std::slice::from_ref(&path), false, "", |_| true).unwrap();
    assert_eq!(core.own_files().iter().map(|(song, place)| (song.id.clone(), place.clone())).collect::<Vec<_>>(), [(id.clone(), path.clone())]);

    // The file says nothing: another program may just not know, but what Timbre wrote is what the user wants
    let named = Song { album: "First".into(), artist: "Ada".into(), ..core.song(&id).unwrap() };
    core.merge(&[named], Default::default());
    core.add_files(std::slice::from_ref(&path), false, "", |_| true).unwrap();
    assert_eq!(core.song(&id).unwrap().album, "First");
    core.add_written(path, "").unwrap();
    let song = core.song(&id).unwrap();
    assert_eq!((song.album.as_str(), song.artist.as_str()), ("", "Unknown artist"));
}

#[test]
fn a_silent_server_can_be_left() {
    let home = folder("silent");
    let core = Core::with(&home.join("library"), &home.join("scratch"), RATE).unwrap();
    // It takes the call and says nothing
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/song", server.local_addr().unwrap());
    let (start, mut asked) = (std::time::Instant::now(), 0);
    let done = core.fetch_file(&address, "test", &home.join("song"), |_, _| { asked += 1; asked < 2 });
    assert_eq!(done, Err("Cancelled".into()));
    assert!(start.elapsed().as_secs() < 10);
}
