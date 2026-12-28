//! What is open, what plays, and what the buttons do

use crate::data::{self, AlbumPage, AlbumRef, ArtistPage, ArtistRef, Book, Found, Library, Playlist, Song, SongRef};
use crate::web;
use crate::care::{Care, Problem};
use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use timbre_library::Repeat;

pub type Queue = timbre_library::Queue<SongRef>;

pub const WINDOW: usize = 400;
/// More would keep a search waiting
const FACES_AT_ONCE: usize = 5;
/// Milliseconds until the next try after an error, and for an artist who has no photo
const FACES_WAIT: f64 = 15_000.0;
const FACES_REST: f64 = 24.0 * 3_600_000.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Home,
    Downloads,
    Playlists,
    Artists,
    /// On a computer, all albums and all songs have a page of their own
    Albums,
    Tracks,
    /// The name of an artist in the library, or `web:` and an id
    Artist(String),
    Album(String),
    Playlist(String),
    Books,
    Book(String),
    Files,
    Search,
    Track(SongRef),
    Settings,
}

impl Place {
    /// The tabs under Music
    pub fn is_music_tab(&self) -> bool {
        matches!(self, Self::Home | Self::Downloads | Self::Playlists | Self::Artists | Self::Albums | Self::Tracks)
    }
    pub fn is_music(&self) -> bool {
        self.is_music_tab() || matches!(self, Self::Artist(_) | Self::Album(_) | Self::Playlist(_))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Sort {
    #[default]
    Recent,
    Title,
    Artist,
}

/// A page from YouTube Music
#[derive(Clone, Debug, PartialEq)]
pub enum Page<T> {
    Loading,
    Ready(T),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    /// With the song to put in it, if any
    NewPlaylist(Option<SongRef>),
    DeletePlaylist(Playlist),
    DeleteDownload(SongRef),
    LastFm,
    AddToPlaylist(SongRef),
    Export,
    // On a computer, in `care.rs`
    Duplicates { groups: Vec<Vec<String>>, failed: usize },
    Problems { checked: usize, problems: Vec<Problem> },
    Missing,
    Statistics,
    Repair(SongRef),
    Tags(SongRef),
    Discord,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SongMenu {
    pub song: SongRef,
    pub x: f64,
    pub y: f64,
}

/// The small menus. Only one is open at a time, and a tap next to it closes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Popover {
    Main,
    Row(String),
    Sleep { custom: bool },
    Queue,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Sleep {
    #[default]
    Off,
    /// Seconds left, and the minutes that were chosen
    In(u32, u32),
    AtEnd,
}

#[derive(Clone, Copy)]
pub struct App {
    pub place: Signal<Place>,
    music_tab: Signal<Place>,
    back: Signal<Vec<Place>>,
    pub width: Signal<u32>,
    pub popover: Signal<Option<Popover>>,
    pub song_menu: Signal<Option<SongMenu>>,
    pub dialog: Signal<Option<Dialog>>,
    pub now_open: Signal<bool>,
    pub toast: Signal<Option<String>>,
    toasts: Signal<u32>,

    pub songs: Signal<Vec<SongRef>>,
    pub favourites: Signal<Vec<SongRef>>,
    pub playlists: Signal<Vec<Playlist>>,
    pub plays: Signal<HashMap<String, u32>>,
    pub positions: Signal<HashMap<String, u32>>,
    pub library: Memo<Rc<Library>>,
    pub books: Memo<Vec<Rc<Book>>>,
    pub sort: Signal<Sort>,
    pub window: Signal<usize>,

    pub queue: Signal<Queue>,
    pub playing: Signal<bool>,
    pub loading: Signal<bool>,
    pub elapsed: Signal<u32>,
    loads: Signal<u32>,
    /// The version of the core's queue that is shown
    seen: Signal<Option<u64>>,
    /// The version of the core's library that is shown
    library_seen: Signal<u64>,
    pub sleep: Signal<Sleep>,
    pub volume: Signal<u32>,

    pub mood: Signal<&'static str>,
    pub feed: Signal<Vec<SongRef>>,
    pub feed_for: Signal<String>,
    pub feed_loading: Signal<bool>,
    pub feed_error: Signal<String>,

    pub query: Signal<String>,
    /// What `found` was found for
    pub searched: Signal<String>,
    pub found: Signal<Found>,
    pub suggestions: Signal<Vec<String>>,
    pub searching: Signal<bool>,
    pub search_error: Signal<String>,
    pub history: Signal<Vec<String>>,
    searches: Signal<u32>,

    pub artists: Signal<HashMap<String, ArtistRef>>,
    pub albums: Signal<HashMap<String, AlbumRef>>,
    pub artist_pages: Signal<HashMap<String, Page<ArtistPage>>>,
    /// Photos of the artists in the library, by name
    faces: Signal<HashMap<String, String>>,
    sure_faces: Signal<HashSet<String>>,
    /// Artists whose photo was looked for in vain since the app opened
    /// Artists without a photo, and when to look again
    faces_missing: Signal<HashMap<String, f64>>,
    looking_for_faces: Signal<bool>,
    pub album_pages: Signal<HashMap<String, Page<AlbumPage>>>,

    pub jobs: Signal<BTreeMap<String, (SongRef, String)>>,
    pub importing: Signal<bool>,
    #[cfg(feature = "made-up")]
    imports: Signal<usize>,

    pub paper: Signal<bool>,
    /// On a computer, instead of the sidebar
    pub top_bar: Signal<bool>,
    pub css: Signal<String>,
    /// The sound outputs there are, and the chosen one
    pub outputs: Signal<Vec<(String, String)>>,
    pub output: Signal<String>,
    /// What to say about the export that is under way
    pub exporting: Signal<Option<String>>,
    pub lastfm: Signal<data::LastFm>,
    pub cache: Signal<(u64, u32)>,
    pub cache_limit: Signal<u32>,
    pub care: Care,

    hold: Signal<Option<(u32, f64, f64)>>,
    holds: Signal<u32>,
    ignore_taps_until: Signal<f64>,
}

impl App {
    /// Call once, in the outermost component
    pub fn start() -> Self {
        let saved = data::load();
        let songs = Signal::new(saved.songs);
        let favourites = Signal::new(saved.favourites);
        let playlists = Signal::new(saved.playlists);
        let positions = Signal::new(saved.positions.into_iter().collect());
        let faces = Signal::new(saved.faces);
        let sure_faces = Signal::new(saved.sure_faces);
        let library = Memo::new(move || {
            let liked: Vec<SongRef> = favourites.read().iter().chain(playlists.read().iter().flat_map(|p| &p.songs)).cloned().collect();
            let faces = faces.read();
            // A song's picture is not the artist: without a photo, a plain person. Only an artist you just have files of is never looked up.
            let plain = |songs: &[SongRef]| (web::has_core() && known_online(songs).is_some()).then(String::new);
            Rc::new(Library::new(&songs.read(), &liked, |name, songs| faces.get(name).cloned().or_else(|| plain(songs))))
        });
        Self {
            place: Signal::new(Place::Home),
            music_tab: Signal::new(Place::Home),
            back: Signal::default(),
            width: Signal::new(web::width()),
            popover: Signal::default(),
            song_menu: Signal::default(),
            dialog: Signal::default(),
            now_open: Signal::default(),
            toast: Signal::default(),
            toasts: Signal::default(),
            songs,
            favourites,
            playlists,
            plays: Signal::new(saved.plays.into_iter().collect()),
            positions,
            library,
            books: Memo::new(move || Book::all(&songs.read(), &positions.read())),
            sort: Signal::default(),
            window: Signal::new(WINDOW),
            queue: Signal::new(Queue::new(saved.queue)),
            playing: Signal::default(),
            loading: Signal::default(),
            elapsed: Signal::default(),
            loads: Signal::default(),
            seen: Signal::default(),
            library_seen: Signal::default(),
            sleep: Signal::default(),
            volume: Signal::new(saved.volume),
            mood: Signal::new("All"),
            feed: Signal::default(),
            feed_for: Signal::default(),
            feed_loading: Signal::default(),
            feed_error: Signal::default(),
            query: Signal::default(),
            searched: Signal::default(),
            found: Signal::default(),
            suggestions: Signal::default(),
            searching: Signal::default(),
            search_error: Signal::default(),
            history: Signal::new(saved.history),
            searches: Signal::default(),
            artists: Signal::default(),
            albums: Signal::default(),
            artist_pages: Signal::default(),
            faces,
            sure_faces,
            faces_missing: Signal::default(),
            looking_for_faces: Signal::default(),
            album_pages: Signal::default(),
            jobs: Signal::default(),
            importing: Signal::default(),
            #[cfg(feature = "made-up")]
            imports: Signal::default(),
            paper: Signal::new(saved.paper),
            top_bar: Signal::new(saved.top_bar),
            css: Signal::new(saved.css),
            outputs: Signal::default(),
            output: Signal::new(saved.output),
            exporting: Signal::default(),
            lastfm: Signal::default(),
            cache: Signal::default(),
            cache_limit: Signal::new(saved.cache_limit),
            care: Care::new(saved.hide_books),
            hold: Signal::default(),
            holds: Signal::default(),
            ignore_taps_until: Signal::default(),
        }
    }

    pub fn narrow(self) -> bool {
        (self.width)() < 780
    }

    pub fn say(mut self, text: impl Into<String>) {
        self.toasts += 1;
        let this = *self.toasts.peek();
        let text = text.into();
        // A longer text takes longer to read
        let time = (text.chars().count() as i32 * 60).clamp(2200, 8000);
        self.toast.set(Some(text));
        spawn_forever(async move {
            web::sleep(time).await;
            if *self.toasts.peek() == this {
                self.toast.set(None);
            }
        });
    }

    /// For what only the finished app can do
    pub fn not_yet(self, what: &str) {
        self.say(format!("{what} isn't built yet"));
    }

    /// What the settings show and nobody announces: the sound outputs and the size of the cache
    pub fn refresh_settings(mut self) {
        spawn_forever(async move {
            self.outputs.set(data::sound_outputs().await);
            self.cache.set(data::cache().await);
        });
        if web::COMPUTER && web::has_core() {
            self.refresh_folders();
        }
    }

    pub fn choose_output(mut self, output: String) {
        self.tell("output", &output);
        self.output.set(output);
    }

    pub fn clear_cache(mut self) {
        self.tell("clearCache", ());
        self.cache.set((0, 0));
        self.say("Offline cache cleared");
    }

    pub fn check_for_updates(self) {
        self.tell(if web::COMPUTER { "checkUpdates" } else { "releases" }, ());
    }

    /// Connects, finishes connecting or disconnects, whichever comes next
    pub fn toggle_lastfm(mut self) {
        let now = self.lastfm.peek().clone();
        if now.name.is_some() {
            self.tell("lastfmDisconnect", ());
        } else if now.pending {
            spawn_forever(async move {
                if let Err(error) = data::ask::<()>("lastfmFinish", ()).await {
                    self.say(error);
                }
                self.look();
            });
        } else {
            self.dialog.set(Some(Dialog::LastFm));
        }
    }

    pub fn connect_lastfm(mut self, key: String, secret: String) {
        if !web::has_core() {
            return self.not_yet("Last.fm");
        }
        spawn_forever(async move {
            match data::ask::<()>("lastfmConnect", serde_json::json!({ "key": key, "secret": secret })).await {
                Ok(()) => {
                    self.dialog.set(None);
                    self.say("Approve in your browser, then finish here.");
                }
                Err(error) => self.say(error),
            }
            self.look();
        });
    }

    pub fn quit(self) {
        if !self.tell("quit", ()) {
            self.not_yet("Quit");
        }
    }

    // Finding your way

    pub fn go(mut self, place: Place) {
        let from = self.place.peek().clone();
        self.close_menus();
        self.now_open.set(false);
        if from == place {
            return;
        }
        self.back.write().push(from);
        self.show(place);
    }

    fn show(mut self, place: Place) {
        if place.is_music_tab() && !(web::COMPUTER && place == Place::Artists) {
            self.music_tab.set(place.clone());
        }
        match &place {
            Place::Artist(key) => self.load_artist(key),
            Place::Album(key) => self.load_album(key),
            _ => {}
        }
        if *self.place.peek() == Place::Search {
            self.stop_searching();
        }
        self.place.set(place);
        if let Some(view) = web::element("main.view") {
            view.set_scroll_top(0);
        }
    }

    /// Back to the tab you last had open under Music
    pub fn go_music(self) {
        let tab = self.music_tab.peek().clone();
        self.go(tab);
    }

    pub fn go_back(mut self) {
        self.close_menus();
        let here = self.place.peek().clone();
        let mut target = None;
        while let Some(place) = self.back.write().pop() {
            if place != here {
                target = Some(place);
                break;
            }
        }
        self.show(target.unwrap_or(match here {
            Place::Book(_) => Place::Books,
            Place::Artist(_) => Place::Artists,
            _ => self.music_tab.peek().clone(),
        }));
    }

    /// The phone's own Back. False when there is nothing left to go back from, so the app can step aside.
    pub fn system_back(mut self) -> bool {
        if self.song_menu.peek().is_some() {
            self.song_menu.set(None);
        } else if *self.now_open.peek() || self.dialog.peek().is_some() {
            self.now_open.set(false);
            self.dialog.set(None);
        } else if !self.place.peek().is_music_tab() || *self.place.peek() == Place::Artists {
            self.go(Place::Home);
        } else {
            return false;
        }
        true
    }

    pub fn go_search(self) {
        self.go(Place::Search);
        spawn_forever(async {
            web::sleep(0).await;
            if let Some(input) = web::element("#search") {
                let _ = input.focus();
            }
        });
    }

    pub fn open_albums(self) {
        if web::COMPUTER {
            return self.go(Place::Albums);
        }
        self.go(Place::Playlists);
        spawn_forever(async {
            web::sleep(0).await;
            if let Some(heading) = web::element("#library-albums") {
                heading.scroll_into_view();
            }
        });
    }

    pub fn close_menus(mut self) {
        if self.popover.peek().is_some() {
            self.popover.set(None);
        }
        if self.song_menu.peek().is_some() {
            self.song_menu.set(None);
        }
    }

    pub fn toggle_popover(mut self, popover: Popover) {
        let open = self.popover.peek().as_ref() == Some(&popover);
        self.close_menus();
        if !open {
            self.popover.set(Some(popover));
        }
    }

    // Pressing and holding a song opens its menu

    pub fn press(mut self, event: &PointerEvent, song: &SongRef) {
        self.ignore_taps_until.set(0.0);
        self.hold.set(None);
        if !matches!(event.pointer_type().as_str(), "touch" | "pen") {
            return;
        }
        self.holds += 1;
        let (id, at, song) = (*self.holds.peek(), event.client_coordinates(), song.clone());
        self.hold.set(Some((id, at.x, at.y)));
        spawn_forever(async move {
            web::sleep(500).await;
            if self.hold.peek().is_some_and(|h| h.0 == id) {
                self.hold.set(None);
                self.open_song_menu(song, at.x, at.y);
            }
        });
    }

    pub fn press_moved(mut self, event: &PointerEvent) {
        let at = event.client_coordinates();
        let moved = self.hold.peek().is_some_and(|(_, x, y)| (at.x - x).hypot(at.y - y) > 10.0);
        if moved {
            self.hold.set(None);
        }
    }

    pub fn press_ended(mut self) {
        if self.hold.peek().is_some() {
            self.hold.set(None);
        }
    }

    /// A mouse that dragged something comes up too, and that is no click
    pub fn dragged(mut self) {
        self.ignore_taps_until.set(web::now() + 100.0);
    }

    /// The finger still has to come up after a menu opened under it, and that is not a tap
    pub fn is_tap(mut self) -> bool {
        let tap = web::now() >= *self.ignore_taps_until.peek();
        self.ignore_taps_until.set(0.0);
        tap
    }

    pub fn open_song_menu(mut self, song: SongRef, x: f64, y: f64) {
        self.press_ended();
        self.close_menus();
        let place = |at: f64, end: f64| at.min(end).max(8.0);
        self.ignore_taps_until.set(web::now() + 1500.0);
        self.song_menu.set(Some(SongMenu { song, x: place(x, web::width() as f64 - 228.0), y: place(y, web::height() - 300.0) }));
    }

    // Playing

    /// In the app, the core plays and keeps the queue, and this shows what it does. True if it was told.
    fn tell(self, name: &str, about: impl serde::Serialize) -> bool {
        if !web::has_core() {
            return false;
        }
        if let Err(error) = data::tell(name, about) {
            self.say(error);
        }
        self.look();
        true
    }

    /// Looks at what the core does. Four times a second, and after each button.
    pub fn look(mut self) {
        if !web::has_core() {
            return;
        }
        let Some(state) = data::state(*self.seen.peek()) else { return };
        fn set<T: PartialEq + 'static>(mut signal: Signal<T>, value: T) {
            if *signal.peek() != value {
                signal.set(value);
            }
        }
        if let Some(queue) = state.queue {
            let mut new = Queue::new(queue.songs);
            new.at = queue.at.min(new.songs.len().saturating_sub(1));
            (new.shuffle, new.repeat, new.autoplay) = (queue.shuffle, queue.repeat, queue.autoplay);
            self.queue.set(new);
            self.seen.set(Some(state.version));
        }
        // Search results don't always say how long a song is. Once it plays, that is known.
        let seconds = state.duration.round() as u32;
        if self.current().is_some_and(|song| seconds > 0 && song.seconds != seconds) {
            let mut queue = self.queue.write();
            let at = queue.at;
            Rc::make_mut(&mut queue.songs[at]).seconds = seconds;
        }
        set(self.playing, state.playing);
        set(self.loading, state.loading);
        set(self.elapsed, state.elapsed as u32);
        set(self.sleep, match state.sleep {
            data::Sleeping::Off => Sleep::Off,
            data::Sleeping::In { left, minutes } => Sleep::In(left.ceil() as u32, minutes),
            data::Sleeping::AtEnd => Sleep::AtEnd,
        });
        if let Some(song) = self.current() {
            let plays = state.plays as u32;
            if plays > 0 && self.plays.peek().get(&song.id) != Some(&plays) {
                self.plays.write().insert(song.id.clone(), plays);
            }
            let elapsed = state.elapsed as u32;
            if song.book && state.playing && self.positions.peek().get(&song.id) != Some(&elapsed) {
                self.positions.write().insert(song.id.clone(), elapsed);
            }
        }
        set(self.exporting, state.export);
        set(self.lastfm, state.lastfm);
        if web::COMPUTER {
            set(self.care.task, state.task);
            set(self.care.discord, state.discord);
            if let Some(volume) = state.volume {
                set(self.volume, (volume * 100.0).round() as u32);
            }
            set(self.care.update, state.update);
        }
        set(self.jobs, state.jobs.into_iter().map(|job| (job.song.id.clone(), (job.song, job.label))).collect());
        if *self.library_seen.peek() != state.library {
            self.library_seen.set(state.library);
            let saved = data::load();
            set(self.songs, saved.songs);
            set(self.favourites, saved.favourites);
            set(self.playlists, saved.playlists);
        }
        for message in state.messages {
            self.say(message);
        }
    }

    /// Hands the core what the user changed. Call once, in the outermost component.
    pub fn remember_changes(self) {
        fn on_change<T: PartialEq + Clone + serde::Serialize + 'static>(part: &'static str, now: impl Fn() -> T + 'static) {
            let mut before = use_hook(|| CopyValue::new(None::<T>));
            use_effect(move || {
                let now = now();
                let changed = before.peek().as_ref().is_some_and(|before| *before != now);
                if changed {
                    data::save(part, &now);
                }
                before.set(Some(now));
            });
        }
        on_change("favourites", move || (self.favourites)());
        on_change("playlists", move || (self.playlists)());
        on_change("searchHistory", move || (self.history)());
        on_change("volume", move || (self.volume)() as f64 / 100.0);
        on_change("theme", move || if (self.paper)() { "Paper" } else { "Dark" });
        if web::COMPUTER {
            on_change("navModel", move || if (self.top_bar)() { "Top bar" } else { "Sidebar" });
            on_change("discordHideBooks", move || (self.care.hide_books)());
        }
        on_change("cssLive", move || (self.css)());
        on_change("cacheMb", move || (self.cache_limit)());
    }

    pub fn play(mut self, songs: Vec<SongRef>, at: usize) {
        if !songs.is_empty() && self.tell("play", serde_json::json!({ "songs": songs, "at": at })) {
            return;
        }
        if !songs.is_empty() {
            self.queue.write().play(songs, at);
            self.begin();
        }
    }

    pub fn shuffle(mut self, songs: Vec<SongRef>) {
        if !self.tell("choose", serde_json::json!({ "shuffle": true })) {
            self.queue.write().shuffle = true;
        }
        let at = web::random(songs.len());
        self.play(songs, at);
    }

    /// A song in a list: the rest of its playlist, book or album comes after it
    pub fn play_with_its_album(self, song: &SongRef) {
        let songs = if let (Place::Playlist(id), false) = (&*self.place.peek(), song.book) {
            self.playlist(id).map(|p| p.songs)
        } else if song.book {
            self.books.peek().iter().find(|b| b.chapters.contains(song)).map(|b| b.chapters.clone())
        } else {
            self.library.peek().albums.iter().find(|a| a.songs.contains(song)).map(|a| a.songs.clone())
        };
        let songs = songs.filter(|s| s.contains(song)).unwrap_or_else(|| vec![song.clone()]);
        let at = songs.iter().position(|s| s == song).unwrap_or(0);
        self.play(songs, at);
    }

    pub fn play_at(mut self, index: usize) {
        if self.tell("playAt", index) {
            return;
        }
        self.queue.write().go_to(index);
        self.begin();
    }

    fn begin(mut self) {
        let Some(song) = self.current() else { return };
        let position = self.positions.peek().get(&song.id).copied().filter(|p| song.book && *p < song.seconds).unwrap_or(0);
        self.elapsed.set(position);
        self.playing.set(true);
        self.loads += 1;
        let load = *self.loads.peek();
        self.loading.set(song.online);
        spawn_forever(async move {
            if song.online {
                web::sleep(300).await;
                if *self.loads.peek() == load {
                    self.loading.set(false);
                }
            }
            if self.queue.peek().runs_out() {
                let similar = data::related(song).await.unwrap_or_default();
                if *self.loads.peek() == load {
                    self.queue.write().add_similar(similar);
                }
            }
        });
    }

    pub fn current(self) -> Option<SongRef> {
        self.queue.peek().current().cloned()
    }

    pub fn toggle(mut self) {
        if self.current().is_some() {
            if !self.tell("toggle", ()) {
                self.playing.toggle();
            }
        } else if let Some(song) = self.songs.peek().iter().find(|song| !song.book).or(self.songs.peek().first()) {
            self.play_with_its_album(song);
        }
    }

    pub fn next(mut self) {
        if self.tell("next", ()) {
            return;
        }
        let next = self.queue.write().following(web::random);
        match next {
            Some(next) => self.play_at(next),
            None => self.playing.set(false),
        }
    }

    pub fn previous(self) {
        if self.tell("previous", ()) {
            return;
        }
        let at = self.queue.peek().at;
        if *self.elapsed.peek() > 3 {
            self.seek(0);
        } else if at > 0 {
            self.play_at(at - 1);
        }
    }

    pub fn seek(mut self, seconds: u32) {
        if !self.tell("seek", seconds) {
            self.elapsed.set(seconds);
        }
    }

    pub fn play_next(mut self, song: &SongRef) {
        if !self.tell("playNext", song) {
            self.queue.write().play_next(song.clone());
        }
        self.say(format!("{} will play next", song.title));
    }

    pub fn enqueue(mut self, song: &SongRef) {
        if !self.tell("enqueue", song) {
            self.queue.write().add(song.clone());
        }
        self.say(format!("Added {} to queue", song.title));
    }

    pub fn cycle_repeat(mut self) {
        let repeat = match self.queue.peek().repeat {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        };
        if !self.tell("choose", serde_json::json!({ "repeat": repeat })) {
            self.queue.write().repeat = repeat;
        }
    }

    pub fn toggle_shuffle(mut self) {
        let shuffle = !self.queue.peek().shuffle;
        if !self.tell("choose", serde_json::json!({ "shuffle": shuffle })) {
            self.queue.write().shuffle = shuffle;
        }
    }

    pub fn toggle_autoplay(mut self) {
        let autoplay = !self.queue.peek().autoplay;
        if !self.tell("choose", serde_json::json!({ "autoplay": autoplay })) {
            self.queue.write().autoplay = autoplay;
        }
    }

    pub fn remove_at(mut self, index: usize) {
        if !self.tell("remove", index) {
            self.queue.write().remove(index);
        }
    }

    pub fn set_volume(mut self, volume: u32) {
        self.volume.set(volume);
        self.tell("volume", volume as f64 / 100.0);
    }

    /// Once a second
    pub fn tick(mut self) {
        if !*self.playing.peek() || *self.loading.peek() {
            return;
        }
        let Some(song) = self.current() else { return };
        let sleep = *self.sleep.peek();
        if let Sleep::In(left, chosen) = sleep {
            if left <= 1 {
                self.sleep.set(Sleep::Off);
                self.playing.set(false);
                self.say("Sleep timer — paused");
                return;
            }
            self.sleep.set(Sleep::In(left - 1, chosen));
        }
        self.elapsed += 1;
        let elapsed = *self.elapsed.peek();
        if elapsed == (song.seconds / 2).min(30) {
            *self.plays.write().entry(song.id.clone()).or_default() += 1;
        }
        if song.book {
            self.positions.write().insert(song.id.clone(), elapsed);
        }
        if elapsed < song.seconds {
            return;
        }
        if sleep == Sleep::AtEnd {
            self.sleep.set(Sleep::Off);
            self.playing.set(false);
        } else if self.queue.peek().repeat == Repeat::One {
            self.seek(0);
        } else {
            self.next();
        }
    }

    pub fn set_sleep(mut self, sleep: Sleep) {
        let told = match sleep {
            Sleep::Off => serde_json::json!({ "kind": "off" }),
            Sleep::In(left, minutes) => serde_json::json!({ "kind": "in", "left": left, "minutes": minutes }),
            Sleep::AtEnd => serde_json::json!({ "kind": "atEnd" }),
        };
        if !self.tell("sleep", told) {
            self.sleep.set(sleep);
        }
        self.popover.set(None);
        self.say(match sleep {
            Sleep::Off => "Sleep timer off".into(),
            Sleep::AtEnd => format!("Stopping at the end of this {}", self.unit()),
            Sleep::In(_, minutes) => format!("Sleeping in {minutes} minutes"),
        });
    }

    /// What ends next: a chapter or a song
    pub fn unit(self) -> &'static str {
        let book = matches!(*self.place.read(), Place::Books | Place::Book(_)) || self.queue.read().current().is_some_and(|s| s.book);
        if book { "chapter" } else { "song" }
    }

    // Favourites and playlists

    pub fn is_favourite(self, song: &Song) -> bool {
        self.favourites.read().iter().any(|s| s.id == song.id)
    }

    pub fn toggle_favourite(mut self, song: &SongRef) {
        let mut favourites = self.favourites.write();
        match favourites.iter().position(|s| s.id == song.id) {
            Some(place) => drop(favourites.remove(place)),
            None => favourites.push(song.clone()),
        }
    }

    pub fn favourites_list(self) -> Playlist {
        Playlist { id: "favourites".into(), name: "Favourites".into(), songs: self.favourites.read().clone() }
    }

    pub fn all_playlists(self) -> Vec<Playlist> {
        std::iter::once(self.favourites_list()).chain(self.playlists.read().iter().cloned()).collect()
    }

    pub fn playlist(self, id: &str) -> Option<Playlist> {
        self.all_playlists().into_iter().find(|p| p.id == id)
    }

    fn change_playlist(mut self, id: &str, change: impl FnOnce(&mut Vec<SongRef>)) {
        if let Some(list) = self.playlists.write().iter_mut().find(|p| p.id == id) {
            change(&mut list.songs);
        }
    }

    pub fn move_in_playlist(self, id: &str, from: usize, to: usize) {
        self.change_playlist(id, |songs| {
            if from < songs.len() && to < songs.len() {
                let song = songs.remove(from);
                songs.insert(to, song);
            }
        });
    }

    pub fn remove_from_playlist(self, id: &str, song: &Song) {
        self.change_playlist(id, |songs| songs.retain(|s| s.id != song.id));
    }

    pub fn add_to_playlist(mut self, list: &Playlist, song: &SongRef) {
        self.change_playlist(&list.id, |songs| {
            if !songs.iter().any(|s| s.id == song.id) {
                songs.push(song.clone());
            }
        });
        self.dialog.set(None);
        self.say(format!("Added to {}", list.name));
    }

    pub fn create_playlist(mut self, name: &str, song: Option<SongRef>) {
        let id = format!("p{}", web::now());
        let name = Some(name.trim()).filter(|n| !n.is_empty()).unwrap_or("New playlist").to_string();
        self.playlists.write().push(Playlist { id: id.clone(), name, songs: song.into_iter().collect() });
        self.dialog.set(None);
        self.go(Place::Playlist(id));
    }

    pub fn delete_playlist(mut self, id: &str) {
        if *self.place.peek() == Place::Playlist(id.into()) {
            self.show(Place::Playlists);
        }
        self.back.write().retain(|p| *p != Place::Playlist(id.into()));
        self.playlists.write().retain(|p| p.id != id);
        self.dialog.set(None);
        self.say("Playlist deleted. Its songs are kept.");
    }

    // Home and search

    pub fn load_home(mut self, mood: &'static str) {
        self.mood.set(mood);
        self.feed_loading.set(true);
        self.feed_error.set(String::new());
        spawn_forever(async move {
            let seed = self.current().filter(|s| s.online).filter(|_| mood == "All");
            let songs = match &seed {
                Some(song) => data::related(song.clone()).await,
                None => data::discover(mood.into()).await,
            };
            if *self.mood.peek() != mood {
                return;
            }
            self.feed_loading.set(false);
            match songs {
                Ok(songs) => {
                    self.feed.set(songs.into_iter().take(30).collect());
                    self.feed_for.set(seed.map(|s| s.artist.clone()).unwrap_or_default());
                }
                Err(_) => self.feed_error.set("Recommendations are unavailable right now.".into()),
            }
        });
    }

    /// A link or words that another app shared, or a YouTube address opened with Timbre
    pub fn open_shared(mut self, text: String) {
        self.dialog.set(None);
        self.go_search();
        if is_link(text.trim()) { self.search(&text) } else { self.type_query(text) }
    }

    fn stop_searching(mut self) {
        self.searches += 1;
        self.searching.set(false);
    }

    /// While typing: suggestions first, results after a short pause
    pub fn type_query(mut self, query: String) {
        self.stop_searching();
        let this = *self.searches.peek();
        let trimmed = query.trim().to_string();
        let link = is_link(&trimmed);
        self.search_error.set(String::new());
        self.suggestions.set(Vec::new());
        self.query.set(query);
        if trimmed.is_empty() {
            self.found.set(Found::default());
            self.searched.set(String::new());
        }
        if trimmed.is_empty() || link {
            return;
        }
        self.searching.set(trimmed.chars().count() > 1);
        spawn_forever(async move {
            web::sleep(120).await;
            if *self.searches.peek() != this {
                return;
            }
            // Neither waits for the other: on a bad connection one of them may take long
            let words = trimmed.clone();
            spawn_forever(async move {
                let suggestions = data::suggest(words).await;
                if *self.searches.peek() == this {
                    self.suggestions.set(suggestions);
                }
            });
            if trimmed.chars().count() > 1 {
                web::sleep(30).await;
                self.run_search(trimmed, this).await;
            }
        });
    }

    /// Enter, a suggestion or a genre
    pub fn search(mut self, query: &str) {
        let query = query.trim().to_string();
        if query.is_empty() {
            return;
        }
        self.stop_searching();
        let this = *self.searches.peek();
        self.query.set(query.clone());
        self.search_error.set(String::new());
        self.searching.set(true);
        self.remember(&query);
        spawn_forever(async move { self.run_search(query, this).await });
    }

    async fn run_search(mut self, query: String, this: u32) {
        if *self.searches.peek() != this {
            return;
        }
        let found = data::search(query.clone()).await;
        if *self.searches.peek() != this {
            return;
        }
        self.searching.set(false);
        match found {
            Ok(found) => {
                self.found.set(found);
                self.searched.set(query);
            }
            Err(error) => self.search_error.set(error),
        }
    }

    pub fn remember(mut self, query: &str) {
        let query = query.trim();
        if !query.is_empty() {
            let mut history = self.history.write();
            history.retain(|h| h.to_lowercase() != query.to_lowercase());
            history.insert(0, query.into());
            history.truncate(20);
        }
    }

    // Artists and albums

    pub fn open_artist(mut self, artist: ArtistRef) {
        let own = self.library.peek().same_artist(&artist.id, &artist.name).map(|a| a.name.clone());
        let key = own.unwrap_or_else(|| format!("web:{}", if artist.id.is_empty() { artist.name.to_lowercase() } else { artist.id.clone() }));
        self.artists.write().insert(key.clone(), artist);
        self.go(Place::Artist(key));
    }

    pub fn open_album(mut self, album: AlbumRef) {
        let key = format!("web:{}", album.id);
        self.albums.write().insert(key.clone(), album);
        self.go(Place::Album(key));
    }

    /// An artist you only have files of is never looked up online
    pub fn load_artist(mut self, key: &str) {
        if matches!(self.artist_pages.peek().get(key), Some(Page::Loading | Page::Ready(_))) {
            return;
        }
        // One of yours is known best by your own songs
        let own = self.online_artist(key);
        let sure = own.is_some();
        let Some(artist) = own.or_else(|| self.artists.peek().get(key).cloned()) else { return };
        let key = key.to_string();
        self.artist_pages.write().insert(key.clone(), Page::Loading);
        spawn_forever(async move {
            let page = data::artist_page(artist).await;
            if let Ok(page) = &page {
                self.keep_face(&key, &page.name, &page.description, &page.artwork, sure && !page.id.is_empty());
            }
            self.artist_pages.write().insert(key, page.map_or_else(Page::Failed, Page::Ready));
        });
    }

    /// An artist in the library, as YouTube Music may know them
    fn online_artist(self, name: &str) -> Option<ArtistRef> {
        let artist = self.library.peek().artist(name)?;
        let song = known_online(&artist.songs)?;
        let on_youtube = if song.online { &song.id } else { &song.source_id };
        Some(ArtistRef { id: song.artist_id.clone(), name: artist.name.clone(), artwork: String::new(), song: on_youtube.clone() })
    }

    /// `sure` when more than the name led to this photo. It replaces what was there, also when the artist
    /// turns out to have none. A photo found by the name alone may be someone else's: it only fills a gap.
    fn keep_face(mut self, name: &str, called: &str, description: &str, photo: &str, sure: bool) {
        let before = self.faces.peek().get(name).cloned().unwrap_or_default();
        if self.library.peek().artist(name).is_none() || (!sure && (photo.is_empty() || !before.is_empty())) {
            return;
        }
        let sure = sure && !photo.is_empty();
        if before == photo && self.sure_faces.peek().contains(name) == sure {
            return;
        }
        if photo.is_empty() {
            self.faces.write().remove(name);
        } else {
            self.faces.write().insert(name.into(), photo.into());
        }
        if sure {
            self.sure_faces.write().insert(name.into());
        }
        data::save_face(name, called, description, photo, sure);
    }

    /// Looks for the photos that are missing or not sure, whenever the library changes or the artists are opened. Call once, in the outermost component.
    pub fn keep_faces(self) {
        use_effect(move || {
            let _ = (self.library.read(), self.place.read());
            self.load_faces();
        });
    }

    /// A few at a time, those in view first
    fn load_faces(mut self) {
        if !web::has_core() || *self.looking_for_faces.peek() {
            return;
        }
        self.looking_for_faces.set(true);
        let taken = Rc::new(RefCell::new(HashSet::<String>::new()));
        let working = Rc::new(std::cell::Cell::new(FACES_AT_ONCE));
        for _ in 0..FACES_AT_ONCE {
            let (taken, working) = (taken.clone(), working.clone());
            spawn_forever(async move {
                let mut wait = FACES_WAIT;
                while let Some(artist) = self.next_face(&taken) {
                    let name = artist.name.clone();
                    let found = data::artist_face(artist).await;
                    let trouble = found.is_err();
                    match found {
                        Ok(found) => {
                            self.keep_face(&name, "", "", &found.artwork, !found.id.is_empty());
                            // A missing photo doesn't appear within the day
                            self.faces_missing.write().insert(name, web::now() + FACES_REST);
                        }
                        // Without a connection, again when the artists are opened
                        Err(_) => drop(self.faces_missing.write().insert(name, web::now() + FACES_WAIT)),
                    }
                    if trouble {
                        web::sleep(wait as i32).await;
                    }
                    wait = if trouble { wait * 2.0 } else { FACES_WAIT };
                }
                working.set(working.get() - 1);
                if working.get() == 0 {
                    self.looking_for_faces.set(false);
                }
            });
        }
    }

    fn next_face(self, taken: &RefCell<HashSet<String>>) -> Option<ArtistRef> {
        let library = self.library.peek().clone();
        let (sure, missing) = (self.sure_faces.peek(), self.faces_missing.peek());
        let now = web::now();
        let mut taken = taken.borrow_mut();
        let first = if *self.place.peek() == Place::Artists { web::first_in_view(".home-artist-grid > *") } else { 0 };
        let (above, below) = library.artists.split_at(first.min(library.artists.len()));
        let next = below.iter().chain(above).filter(|a| !sure.contains(&a.name) && missing.get(&a.name).map_or(true, |until| *until <= now) && !taken.contains(&a.name)).find_map(|a| self.online_artist(&a.name))?;
        taken.insert(next.name.clone());
        Some(next)
    }

    pub fn load_album(mut self, key: &str) {
        if matches!(self.album_pages.peek().get(key), Some(Page::Loading | Page::Ready(_))) {
            return;
        }
        let Some(album) = self.albums.peek().get(key).cloned() else { return };
        let key = key.to_string();
        self.album_pages.write().insert(key.clone(), Page::Loading);
        spawn_forever(async move {
            let page = data::album_page(album).await;
            self.album_pages.write().insert(key, page.map_or_else(Page::Failed, Page::Ready));
        });
    }

    // Songs coming in and going out

    pub fn download(self, song: &SongRef) {
        if song.online && self.tell("download", song) {
            return;
        }
        if !song.online {
            return self.save_audio(song, "Original");
        }
        if self.songs.peek().iter().any(|s| s.downloaded && s.source_id == song.id) {
            return self.say("Already downloaded");
        }
        if self.jobs.peek().contains_key(&song.id) {
            return;
        }
        #[cfg(feature = "made-up")]
        self.made_up_download(song);
    }

    #[cfg(feature = "made-up")]
    fn made_up_download(mut self, song: &SongRef) {
        self.jobs.write().insert(song.id.clone(), (song.clone(), "Preparing download…".into()));
        let song = song.clone();
        spawn_forever(async move {
            let id = song.id.clone();
            let progress = |percent: u32| match self.jobs.clone().write().get_mut(&id) {
                Some(job) => {
                    job.1 = format!("Downloading {percent}%");
                    true
                }
                None => false,
            };
            if let Some(saved) = data::download(song, progress).await {
                self.jobs.write().remove(&id);
                self.songs.write().push(saved);
                self.say("Downloaded");
            }
        });
    }

    /// Saves one song where the user wants it
    pub fn save_audio(self, song: &SongRef, format: &'static str) {
        if !web::has_core() {
            return self.not_yet("Saving a copy of a file");
        }
        let song = song.clone();
        spawn_forever(async move {
            match data::ask::<bool>("saveAudio", serde_json::json!({ "song": song, "format": format })).await {
                Ok(true) => self.say("Audio saved"),
                Ok(false) => {}
                Err(error) => self.say(error),
            }
        });
    }

    /// Saves songs of the library as one ZIP file
    pub fn export(mut self, ids: Vec<String>, format: &'static str) {
        self.dialog.set(None);
        if !web::has_core() {
            return self.not_yet("Exporting");
        }
        spawn_forever(async move {
            match data::ask::<bool>("exportLibrary", serde_json::json!({ "ids": ids, "format": format })).await {
                Ok(done) => self.say(if done { "Library exported" } else { "Export cancelled" }),
                Err(error) => self.say(error),
            }
        });
    }

    /// Songs, playlists and choices as one file, without the music
    pub fn copy_library(self) {
        if !web::has_core() {
            return self.not_yet("Saving a copy of the library");
        }
        spawn_forever(async move {
            match data::ask::<bool>("copyLibrary", serde_json::json!({})).await {
                Ok(true) => self.say("Copy of the library saved, without the music"),
                Ok(false) => {}
                Err(error) => self.say(error),
            }
        });
    }

    pub fn cancel_export(self) {
        self.tell("cancelExport", ());
    }

    pub fn cancel_download(mut self, id: &str) {
        if self.tell("cancelDownload", id) {
            return;
        }
        self.jobs.write().remove(id);
    }

    pub fn delete_download(mut self, song: &Song) {
        if web::has_core() {
            self.dialog.set(None);
            match data::tell("deleteDownload", &song.id) {
                Ok(()) => self.say("Download deleted"),
                Err(error) => self.say(error),
            }
            return self.look();
        }
        let was_current = self.queue.write().forget(&song.id);
        if was_current {
            self.playing.set(false);
            self.elapsed.set(0);
        }
        self.songs.write().retain(|s| s.id != song.id);
        self.favourites.write().retain(|s| s.id != song.id);
        for list in self.playlists.write().iter_mut() {
            list.songs.retain(|s| s.id != song.id);
        }
        self.dialog.set(None);
        self.say("Download deleted");
    }

    pub fn import(mut self, folder: bool, books: bool) {
        self.close_menus();
        if web::has_core() {
            self.importing.set(true);
            spawn_forever(async move {
                let answer = data::ask::<Option<(usize, usize)>>("import", serde_json::json!({ "folder": folder, "books": books })).await;
                self.importing.set(false);
                match answer {
                    Ok(Some((songs, 0))) => self.say(format!("Imported {songs} tracks")),
                    Ok(Some((songs, lost))) => self.say(format!("Imported {songs} tracks. {lost} could not be read.")),
                    Ok(None) => return,
                    Err(error) => return self.say(error),
                }
                self.look();
                if books { self.go(Place::Books) } else { self.go_music() }
            });
            return;
        }
        #[cfg(feature = "made-up")]
        self.made_up_import(books);
    }

    #[cfg(feature = "made-up")]
    fn made_up_import(mut self, books: bool) {
        self.importing.set(true);
        self.imports += 1;
        let turn = *self.imports.peek();
        spawn_forever(async move {
            let songs = data::import(books, turn).await;
            self.importing.set(false);
            self.say(format!("Imported {} tracks", songs.len()));
            self.songs.write().extend(songs);
            if books { self.go(Place::Books) } else { self.go_music() }
        });
    }
}

pub fn is_link(query: &str) -> bool {
    let query = query.to_lowercase();
    query.starts_with("http:") || query.starts_with("https:")
}

/// A song through which YouTube Music can be asked about its artist, best one that says who that is
fn known_online(songs: &[SongRef]) -> Option<&SongRef> {
    let online = || songs.iter().filter(|s| s.online || !s.source_id.is_empty());
    online().find(|s| !s.artist_id.is_empty()).or_else(|| online().next())
}

/// Songs without the doubles
pub fn once(songs: impl Iterator<Item = SongRef>) -> Vec<SongRef> {
    let mut seen = HashSet::new();
    songs.filter(|s| seen.insert(s.id.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Today's app doesn't know who sings the songs that autoplay brought
    #[test]
    fn asks_about_an_artist_through_the_best_song() {
        let song = |id: &str, artist_id: &str, online: bool| Rc::new(Song { id: id.into(), artist_id: artist_id.into(), online, ..Song::default() });
        let id = |songs: &[SongRef]| known_online(songs).map(|s| s.id.clone());
        assert_eq!(id(&[song("file", "", false)]), None);
        assert_eq!(id(&[song("file", "", false), song("radio", "", true)]).as_deref(), Some("radio"));
        assert_eq!(id(&[song("radio", "", true), song("search", "UC1", true)]).as_deref(), Some("search"));
    }
}
