//! With a stand-in for YouTube. Needs `ffmpeg`, to make a song that can be read.

use std::collections::BTreeMap;
use std::fs;
use std::future::Future;
use std::path::PathBuf;
use std::pin::pin;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, SystemTime};
use timbre_downloads::*;
use timbre_library::{Kind, Playlist, Saved, Song, Songs};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!("timbre-downloads-{}-{}", std::process::id(), NUMBER.fetch_add(1, SeqCst)));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }
    fn names(&self, folder: &str) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(self.0.join(folder)).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Gives a song in pieces. After `breaks_at` pieces it does what `then` says, once.
struct YouTube {
    song: Vec<u8>,
    pieces: AtomicU32,
    opened: AtomicU32,
    breaks_at: u32,
    then: Mutex<Option<Then>>,
}

enum Then {
    Fail,
    Replace(Vec<u8>),
    /// Never answers
    Hang,
}

impl YouTube {
    fn new(song: Vec<u8>) -> YouTube {
        YouTube { song, pieces: AtomicU32::new(0), opened: AtomicU32::new(0), breaks_at: 0, then: Mutex::new(None) }
    }
    fn that(song: Vec<u8>, breaks_at: u32, then: Then) -> YouTube {
        YouTube { breaks_at, then: Mutex::new(Some(then)), ..YouTube::new(song) }
    }
}

impl Online for YouTube {
    type Stream = Vec<u8>;
    async fn open(&self, _: &str) -> Result<Remote<Vec<u8>>, String> {
        self.opened.fetch_add(1, SeqCst);
        Ok(Remote { size: self.song.len() as u64, stream: self.song.clone() })
    }
    async fn read(&self, stream: &mut Vec<u8>, at: u64) -> Result<Vec<u8>, Broken<Vec<u8>>> {
        if self.pieces.fetch_add(1, SeqCst) == self.breaks_at {
            let then = self.then.lock().unwrap().take();
            match then {
                Some(Then::Fail) => return Err(Broken::Failed("YouTube can't be reached".into())),
                Some(Then::Replace(song)) => return Err(Broken::Replaced(Remote { size: song.len() as u64, stream: song })),
                Some(Then::Hang) => std::future::pending().await,
                None => {}
            }
        }
        let rest = &stream[at as usize..];
        Ok(rest[..rest.len().min(4000)].to_vec())
    }
}

fn poll<F: Future>(future: std::pin::Pin<&mut F>) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(Waker::noop()))
}

/// Nothing here waits, unless it hangs.
fn run<F: Future>(future: F) -> F::Output {
    match poll(pin!(future)) {
        Poll::Ready(answer) => answer,
        Poll::Pending => panic!("it hangs"),
    }
}

fn tone(folder: &Folder, file: &str, seconds: u32) -> Vec<u8> {
    let path = folder.0.join(file);
    let codec = if file.ends_with("webm") { "libopus" } else { "aac" };
    let source = format!("sine=duration={seconds}");
    let run = Command::new("ffmpeg").args(["-loglevel", "error", "-y", "-f", "lavfi", "-i", &source, "-c:a", codec]).arg(&path).status().expect("ffmpeg is installed");
    assert!(run.success());
    fs::read(path).unwrap()
}

const ID: &str = "GmK5_lnQU-E";

fn song() -> Song {
    Song { id: ID.into(), title: "Sweet Caroline".into(), artist: "Neil Diamond".into(), artist_id: "UC1".into(), album: "Brother Love".into(), artwork: "https://i.ytimg.com/x.jpg".into(), ..Song::default() }
}

fn cache(folder: &Folder) -> Cache {
    Cache::open(folder.0.join("cache"), 512).unwrap()
}

#[test]
fn a_download_becomes_a_local_song() {
    let folder = Folder::new();
    for (file, format) in [("a.webm", "WEBM"), ("a.m4a", "M4A")] {
        let bytes = tone(&folder, file, 3);
        let downloads = Downloads::open(folder.0.join("audio")).unwrap();
        let heard = Mutex::new(Vec::new());
        let done = run(downloads.download(&YouTube::new(bytes.clone()), &cache(&folder), &song(), 9.0, |at, of| heard.lock().unwrap().push((at, of)))).unwrap();
        assert_eq!(fs::read(&done.path).unwrap(), bytes);
        assert_eq!(done.path, folder.0.join("audio").join(format!("download-{ID}.{}", format.to_lowercase())));
        let heard = heard.into_inner().unwrap();
        assert_eq!((heard[0], *heard.last().unwrap()), ((0, bytes.len() as u64), (bytes.len() as u64, bytes.len() as u64)));
        assert!(heard.is_sorted() && heard.len() > 3);
        let saved = done.song;
        assert!(saved.id.starts_with("local:") && saved.id.len() == 42, "{}", saved.id);
        assert_eq!((saved.kind, saved.downloaded, saved.source_id.as_str(), saved.format.as_str(), saved.added), (Kind::Local, true, ID, format, 9.0));
        assert_eq!((saved.title.as_str(), saved.artist.as_str(), saved.artist_id.as_str(), saved.album.as_str()), ("Sweet Caroline", "Neil Diamond", "UC1", "Brother Love"));
        assert_eq!((saved.artwork.as_str(), saved.source_artwork.as_str()), (song().artwork.as_str(), song().artwork.as_str()));
        assert!((saved.duration - 3.0).abs() < 0.1 && saved.size == bytes.len() as f64);
        fs::remove_dir_all(folder.0.join("audio")).unwrap();
    }
}

#[test]
fn a_song_in_the_cache_is_copied_without_internet() {
    let folder = Folder::new();
    let (cache, youtube) = (cache(&folder), YouTube::new(tone(&folder, "a.webm", 1)));
    run(cache.keep(&youtube, ID)).unwrap();
    let downloads = Downloads::open(folder.0.join("audio")).unwrap();
    let offline = YouTube::that(Vec::new(), 0, Then::Fail);
    let done = run(downloads.download(&offline, &cache, &song(), 0.0, |_, _| {})).unwrap();
    assert_eq!(fs::read(done.path).unwrap(), youtube.song);
    assert_eq!(offline.opened.load(SeqCst), 0);
}

#[test]
fn a_damaged_copy_in_the_cache_is_replaced() {
    let folder = Folder::new();
    let cache = cache(&folder);
    run(cache.keep(&YouTube::new(vec![7; 9000]), ID)).unwrap();
    let downloads = Downloads::open(folder.0.join("audio")).unwrap();
    let youtube = YouTube::new(tone(&folder, "a.webm", 1));
    let done = run(downloads.download(&youtube, &cache, &song(), 0.0, |_, _| {})).unwrap();
    assert_eq!(fs::read(done.path).unwrap(), youtube.song);
    assert_eq!(cache.get(ID), None);
}

/// Counts how often it is woken
struct Alarm(AtomicU32);

impl std::task::Wake for Alarm {
    fn wake(self: std::sync::Arc<Self>) {
        self.0.fetch_add(1, SeqCst);
    }
}

#[test]
fn who_asks_for_a_song_on_its_way_waits_for_it() {
    let folder = Folder::new();
    let cache = cache(&folder);
    let (hanging, second) = (YouTube::that(vec![1; 9000], 1, Then::Hang), YouTube::new(vec![2; 9000]));
    let alarm = std::sync::Arc::new(Alarm(AtomicU32::new(0)));
    let waker = Waker::from(alarm.clone());
    // The app may wait for it on another thread
    fn can_move<T: Send>(future: T) -> T {
        future
    }
    let mut waiting = pin!(can_move(cache.keep(&second, ID)));
    {
        let mut first = pin!(cache.keep(&hanging, ID));
        assert!(poll(first.as_mut()).is_pending());
        assert!(waiting.as_mut().poll(&mut Context::from_waker(&waker)).is_pending());
        assert_eq!((second.opened.load(SeqCst), alarm.0.load(SeqCst)), (0, 0));
    }
    // The first was cancelled, so the second fetches the song itself
    assert_eq!(alarm.0.load(SeqCst), 1);
    let Poll::Ready(Ok(path)) = waiting.as_mut().poll(&mut Context::from_waker(&waker)) else { panic!() };
    assert_eq!(fs::read(path).unwrap(), second.song);
}

#[test]
fn a_failed_or_cancelled_download_leaves_nothing() {
    let folder = Folder::new();
    let (cache, downloads) = (cache(&folder), Downloads::open(folder.0.join("audio")).unwrap());
    let bytes = tone(&folder, "a.webm", 1);
    let failed = run(downloads.download(&YouTube::that(bytes.clone(), 1, Then::Fail), &cache, &song(), 0.0, |_, _| {}));
    assert_eq!(failed.unwrap_err(), "YouTube can't be reached");
    let no_song = run(downloads.download(&YouTube::new(vec![7; 9000]), &cache, &song(), 0.0, |_, _| {}));
    assert!(no_song.is_err());
    assert_eq!(folder.names("audio"), [""; 0]);
    {
        let hanging = YouTube::that(bytes.clone(), 1, Then::Hang);
        let track = song();
        let mut download = pin!(downloads.download(&hanging, &cache, &track, 0.0, |_, _| {}));
        assert!(poll(download.as_mut()).is_pending());
        assert_eq!(folder.names("audio").len(), 1);
    }
    assert_eq!(folder.names("audio"), [""; 0]);
    // The place is free again
    run(downloads.download(&YouTube::new(bytes), &cache, &song(), 0.0, |_, _| {})).unwrap();
}

#[test]
fn another_version_starts_from_its_beginning() {
    let folder = Folder::new();
    let (first, second) = (tone(&folder, "a.webm", 2), tone(&folder, "b.webm", 1));
    let downloads = Downloads::open(folder.0.join("audio")).unwrap();
    let youtube = YouTube::that(first, 2, Then::Replace(second.clone()));
    let done = run(downloads.download(&youtube, &cache(&folder), &song(), 0.0, |_, _| {})).unwrap();
    assert_eq!(fs::read(done.path).unwrap(), second);
}

#[test]
fn two_downloads_at_once_and_no_song_twice() {
    let folder = Folder::new();
    let (cache, downloads) = (cache(&folder), Downloads::open(folder.0.join("audio")).unwrap());
    let hang = || YouTube::that(vec![0; 9000], 0, Then::Hang);
    let (one, two, three) = (hang(), hang(), hang());
    let songs = ["aaaaaaaaaaa", "bbbbbbbbbbb", "ccccccccccc"].map(|id| Song { id: id.into(), ..song() });
    let mut first = pin!(downloads.download(&one, &cache, &songs[0], 0.0, |_, _| {}));
    assert!(poll(first.as_mut()).is_pending());
    assert!(run(downloads.download(&two, &cache, &songs[0], 0.0, |_, _| {})).is_err());
    let mut second = pin!(downloads.download(&two, &cache, &songs[1], 0.0, |_, _| {}));
    assert!(poll(second.as_mut()).is_pending());
    assert_eq!(run(downloads.download(&three, &cache, &songs[2], 0.0, |_, _| {})).unwrap_err(), "Wait for the current downloads to finish.");
}

#[test]
fn what_is_no_song_from_youtube_is_refused() {
    let folder = Folder::new();
    let (cache, downloads) = (cache(&folder), Downloads::open(folder.0.join("audio")).unwrap());
    for id in ["local:1", "../../../ab", "", "äbcdefghij"] {
        assert!(run(downloads.download(&YouTube::new(vec![1; 10]), &cache, &Song { id: id.into(), ..song() }, 0.0, |_, _| {})).is_err());
        assert!(run(cache.keep(&YouTube::new(vec![1; 10]), id)).is_err() && cache.get(id).is_none());
    }
    // A live stream has no size
    assert_eq!(run(cache.keep(&YouTube::new(Vec::new()), ID)).unwrap_err(), "Live streams cannot be downloaded.");
}

#[test]
fn a_download_is_found_while_its_file_is_there() {
    let folder = Folder::new();
    let path = folder.0.join("download.webm");
    fs::write(&path, "x").unwrap();
    let local = Song { id: "local:1".into(), downloaded: true, source_id: ID.into(), ..Song::default() };
    let imported = Song { id: "local:2".into(), source_id: ID.into(), ..Song::default() };
    let files: BTreeMap<_, _> = [("local:1", &path), ("local:2", &path)].map(|(id, path)| (id.into(), path.to_str().unwrap().into())).into();
    assert_eq!(existing(ID, [&imported, &local], &files), Some(&local));
    assert_eq!(existing("aaaaaaaaaaa", [&local], &files), None);
    fs::remove_file(&path).unwrap();
    assert_eq!(existing(ID, [&local], &files), None);
}

#[test]
fn only_downloads_in_the_apps_folder_are_deleted() {
    let folder = Folder::new();
    let audio = folder.0.join("audio");
    fs::create_dir_all(audio.join("deeper")).unwrap();
    let song = |downloaded| Song { id: "local:1".into(), downloaded, ..Song::default() };
    let at = |place: &str| BTreeMap::from([("local:1".to_owned(), place.to_owned())]);
    let (own, other) = (audio.join("a.webm"), folder.0.join("precious.webm"));
    fs::write(&own, "x").unwrap();
    fs::write(&other, "x").unwrap();
    let round = format!("{}/../precious.webm", audio.display());
    for place in [other.to_str().unwrap(), &round, "content://media/1", audio.join("deeper").to_str().unwrap(), "", "/"] {
        assert_eq!(delete(&song(true), &at(place), &audio).unwrap_err(), "This file is not a Timbre download.", "{place}");
    }
    assert!(delete(&song(false), &at(own.to_str().unwrap()), &audio).is_err());
    assert!(delete(&song(true), &BTreeMap::new(), &audio).is_err());
    assert!(own.exists() && other.exists());
    delete(&song(true), &at(own.to_str().unwrap()), &audio).unwrap();
    assert!(!own.exists());
    // Gone already is as good
    delete(&song(true), &at(own.to_str().unwrap()), &audio).unwrap();
}

#[test]
fn forgetting_a_song_keeps_the_queue_where_it_is() {
    let songs = |ids: &str| Songs { songs: ids.chars().map(|id| Song { id: id.into(), ..Song::default() }).collect(), ..Songs::default() };
    let ids = |list: &Songs| list.songs.iter().map(|song| song.id.as_str()).collect::<String>();
    // The queue, where it is, and where it should be without x
    for (queue, index, after) in [("xaxb", 3, 1), ("axb", 1, 1), ("ax", 1, 0), ("abx", 0, 0), ("x", 0, -1), ("ab", -1, -1), ("", -1, -1)] {
        let mut saved = Saved { queue: songs(queue), index, library: songs("ax"), favourites: songs("xb"), playlists: vec![Playlist { tracks: songs("axa"), ..Playlist::default() }], ..Saved::default() };
        forget(&mut saved, "x");
        assert_eq!((ids(&saved.queue), saved.index), (queue.replace('x', ""), after), "{queue} at {index}");
        assert_eq!((ids(&saved.library), ids(&saved.favourites), ids(&saved.playlists[0].tracks)), ("a".into(), "b".into(), "aa".into()));
    }
}

/// A copy of so many MB that was last used so many minutes ago, without taking the space
fn put(folder: &Folder, id: &str, mb: u64, minutes: u64) {
    let file = fs::File::create(folder.0.join(format!("cache/{id}.audio"))).unwrap();
    file.set_len(mb << 20).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(minutes * 60)).unwrap();
}

#[test]
fn the_oldest_copies_make_room_but_never_the_next_song() {
    let folder = Folder::new();
    let cache = cache(&folder);
    put(&folder, "aaaaaaaaaaa", 100, 50);
    put(&folder, "bbbbbbbbbbb", 100, 40);
    put(&folder, "ccccccccccc", 100, 30);
    put(&folder, "ddddddddddd", 100, 20);
    cache.protect(&["aaaaaaaaaaa"]);
    // Playing it makes it the newest
    cache.get("bbbbbbbbbbb").unwrap();
    let status = cache.set_limit(300);
    assert_eq!((status.bytes, status.tracks, status.limit, status.working), (300 << 20, 3, 300 << 20, 0));
    assert_eq!(folder.names("cache"), ["aaaaaaaaaaa.audio", "bbbbbbbbbbb.audio", "ddddddddddd.audio"]);
    assert_eq!((cache.set_limit(1).limit, cache.set_limit(9999).limit), (128 << 20, 4096 << 20));
    assert_eq!(folder.names("cache"), ["aaaaaaaaaaa.audio"]);
    assert_eq!(cache.clear().tracks, 0);
}

#[test]
fn a_song_larger_than_the_cache_is_not_kept() {
    let folder = Folder::new();
    let cache = Cache::open(folder.0.join("cache"), 128).unwrap();
    let youtube = YouTube::new(vec![0; (128 << 20) + 1]);
    assert_eq!(run(cache.keep(&youtube, ID)).unwrap_err(), "Track exceeds offline cache limit");
    assert_eq!(youtube.pieces.load(SeqCst), 0);
}

#[test]
fn a_copy_is_fetched_once_and_two_at_a_time() {
    let folder = Folder::new();
    let cache = cache(&folder);
    let youtube = YouTube::new(vec![5; 9000]);
    let path = run(cache.keep(&youtube, ID)).unwrap();
    assert_eq!(fs::read(&path).unwrap(), youtube.song);
    assert_eq!(run(cache.keep(&youtube, ID)).unwrap(), path);
    assert_eq!((youtube.opened.load(SeqCst), cache.get(ID)), (1, Some(path)));
    let hang = || YouTube::that(vec![0; 9000], 0, Then::Hang);
    let (one, two) = (hang(), hang());
    {
        let mut first = pin!(cache.keep(&one, "aaaaaaaaaaa"));
        let mut second = pin!(cache.keep(&two, "bbbbbbbbbbb"));
        assert!(poll(first.as_mut()).is_pending() && poll(second.as_mut()).is_pending());
        assert_eq!(cache.status().working, 2);
        assert!(run(cache.keep(&youtube, "ccccccccccc")).is_err());
    }
    assert_eq!((cache.status().working, folder.names("cache").len()), (0, 1));
    run(cache.keep(&youtube, "ccccccccccc")).unwrap();
}

/// Empties the cache in the middle of a song
struct Emptying<'a>(&'a Cache, YouTube);

impl Online for Emptying<'_> {
    type Stream = Vec<u8>;
    async fn open(&self, id: &str) -> Result<Remote<Vec<u8>>, String> {
        self.1.open(id).await
    }
    async fn read(&self, stream: &mut Vec<u8>, at: u64) -> Result<Vec<u8>, Broken<Vec<u8>>> {
        self.0.clear();
        self.1.read(stream, at).await
    }
}

#[test]
fn a_song_on_its_way_doesnt_come_back_into_an_emptied_cache() {
    let folder = Folder::new();
    let cache = cache(&folder);
    assert!(run(cache.keep(&Emptying(&cache, YouTube::new(vec![5; 9000])), ID)).is_err());
    assert_eq!(folder.names("cache"), [""; 0]);
}

#[test]
fn leftovers_of_a_killed_app_are_removed() {
    let folder = Folder::new();
    for name in ["cache", "audio"] {
        fs::create_dir(folder.0.join(name)).unwrap();
        fs::write(folder.0.join(name).join("download-x-1.part"), "half").unwrap();
        fs::write(folder.0.join(name).join("aaaaaaaaaaa.audio"), "whole").unwrap();
    }
    cache(&folder);
    Downloads::open(folder.0.join("audio")).unwrap();
    assert_eq!((folder.names("cache"), folder.names("audio")), (vec!["aaaaaaaaaaa.audio".into()], vec!["aaaaaaaaaaa.audio".into()]));
}
